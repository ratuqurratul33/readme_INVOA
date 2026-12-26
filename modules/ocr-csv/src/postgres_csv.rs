use super::*;
use crate::units::divide_scaled_price;
use std::collections::HashMap;

pub(super) fn load_keys(tx: &mut Transaction<'_>, ctx: &mut ProfileContext) -> Result<()> {
    let p = &ctx.profile_id;
    for r in tx.query("SELECT id,name FROM menu_items WHERE profile_id=$1", &[p])? {
        ctx.menus.push(MenuSnapshot {
            id: r.get(0),
            name: r.get(1),
        });
    }
    for r in tx.query(
        "SELECT m.name, i.name
         FROM menu_items m
         JOIN menu_compositions c ON c.menu_item_id=m.id
         JOIN recipe_lines l ON l.recipe_component_id=c.recipe_component_id
         JOIN ingredients i ON i.id=l.ingredient_id
         WHERE m.profile_id=$1",
        &[p],
    )? {
        ctx.existing_recipe_keys.insert(format!(
            "{}::{}",
            normalize_key(r.get(0)),
            normalize_key(r.get(1))
        ));
    }
    for r in tx.query(
        "SELECT i.invoice_number, l.item_name_snapshot
         FROM invoices i
         JOIN invoice_lines l ON l.invoice_id=i.id
         WHERE i.profile_id=$1",
        &[p],
    )? {
        ctx.existing_invoice_keys.insert(format!(
            "{}::{}",
            normalize_key(r.get(0)),
            normalize_key(r.get(1))
        ));
    }
    for r in tx.query(
        "SELECT title, to_char(expense_date, 'YYYY-MM-DD'), amount_rp
         FROM expenses
         WHERE profile_id=$1",
        &[p],
    )? {
        ctx.existing_expense_keys.insert(format!(
            "{}::{}::{}",
            normalize_key(r.get(0)),
            normalize_key(r.get(1)),
            r.get::<_, i64>(2)
        ));
    }
    for r in tx.query(
        "SELECT dataset_type, content_fingerprint
         FROM import_batches
         WHERE profile_id=$1
         AND status='confirmed'",
        &[p],
    )? {
        if let Ok(dataset) = serde_json::from_value(Value::String(r.get(0))) {
            ctx.existing_batch_fingerprints.insert((dataset, r.get(1)));
        }
    }
    Ok(())
}

impl PostgresImportStore<'_> {
    pub fn confirm_csv(
        &mut self,
        preview: &CsvImportPreview,
        version: u32,
        key: &str,
    ) -> Result<ConfirmCsvResult> {
        let p = self.profile;
        let mut sink = self.begin("csv", key)?;
        if let Some(previous) = &sink.replay
            && (previous["version"] != version
                || version != preview.version
                || previous["fingerprint"] != preview.content_fingerprint
                || previous["dataset"] != preview.dataset.as_str())
        {
            return Err(duplicate());
        }
        let result = confirm_csv_import(&mut sink, preview, p, version, key)?;
        sink.tx.commit()?;
        Ok(result)
    }
}

impl CsvImportSink for Sink<'_> {
    fn find_idempotent_import(&self, _: &str, _: &str) -> Option<ConfirmCsvResult> {
        serde_json::from_value(self.replay.as_ref()?["result"].clone()).ok()
    }
    fn has_batch_fingerprint(&self, _: &str, dataset: CsvDataset, fingerprint: &str) -> bool {
        self.ctx
            .existing_batch_fingerprints
            .contains(&(dataset, fingerprint.to_owned()))
    }
    fn commit_csv_import(&mut self, b: &CsvImportPreview, key: &str) -> Result<ConfirmCsvResult> {
        if self.replay.is_some() {
            return Err(duplicate());
        }
        if b.raw_rows.len() > MAX_CSV_ROWS {
            return Err(invalid());
        }
        // Re-evaluate corrected cells against live data, including previously imported rows.
        let (rows, summary, impact) = csv_import::evaluate_rows(
            b.dataset,
            &b.raw_rows,
            &b.mapping,
            &b.row_overrides,
            &self.ctx,
            b.expense_mode,
        );
        if rows != b.rows || summary != b.summary || impact != b.impact {
            return Err(stale());
        }
        let p = &b.profile_id;
        let id = &b.batch_id;
        let source = match b.mapping_source {
            MappingSource::Ai => "ai",
            MappingSource::Manual => "manual",
            MappingSource::LocalFallback => "local_fallback",
        };
        self.tx.execute(
            "INSERT INTO import_batches(id, profile_id, dataset_type, filename, content_fingerprint,
                 column_mapping_json, mapping_source, valid_count, duplicate_count, error_count, status,
                 confirmed_by, confirmed_at) VALUES($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, 'confirmed',
                 $11, now())",
            &[id,p,&b.dataset.as_str(),&b.filename,&b.content_fingerprint,&json!(b.mapping),&source,&(summary.valid as i32),&(summary.duplicate as i32),&(summary.error as i32),&self.owner])?;
        let mut recipes = HashMap::new();
        let mut invoices = HashMap::new();
        for row in rows {
            let v = &row.values;
            let status = match row.status {
                CsvRowStatus::Error => "error",
                CsvRowStatus::Duplicate => "duplicate",
                CsvRowStatus::Valid => {
                    match b.dataset {
                        CsvDataset::Customer => {
                            self.tx.execute(
                                "INSERT INTO partners(id, profile_id, role, name, phone) VALUES(gen_random_uuid()::text, $1,
                                     'customer', $2, nullif($3, ''))",
                                &[p,&v["Pelanggan"],&v["Telepon"]])?;
                        }
                        CsvDataset::Material => self.material(v, id)?,
                        CsvDataset::Recipe => self.recipe(v, &mut recipes)?,
                        CsvDataset::Invoice => self.invoice(v, &mut invoices)?,
                        CsvDataset::Expense => self.expense(v, b.expense_mode)?,
                    }
                    "imported"
                }
            };
            self.tx.execute(
                "INSERT INTO import_rows(id, profile_id, batch_id, row_index, row_status,
                     duplicate_fingerprint, payload_json, issues_json) VALUES(gen_random_uuid()::text, $1,
                     $2, $3, $4, $5, $6, $7)",
                &[p,id,&(row.row_index as i32),&status,&row.duplicate_fingerprint,&json!(v),&json!(row.issues)])?;
        }
        let result = ConfirmCsvResult {
            replayed: false,
            batch_id: id.clone(),
            status: ImportBatchStatus::Confirmed,
            imported_count: summary.valid,
            duplicate_count: summary.duplicate,
            error_count: summary.error,
        };
        self.tx.execute(
            "INSERT INTO audit_logs(id, profile_id, actor_user_id, source_channel, action, entity_type,
                 entity_id, plan_version, after_json, outcome, trace_id) VALUES(gen_random_uuid()::text,
                 $1, $2, 'csv', 'confirm_csv_import', 'import_batch', $3, $4, $5, 'success', $6)",
            &[p,&self.owner,id,&(b.version as i32),&json!({"result":result,"version":b.version,"fingerprint":b.content_fingerprint,"dataset":b.dataset}),&key])?;
        Ok(result)
    }
}

type Cells = HashMap<String, String>;
impl Sink<'_> {
    fn expense(&mut self, v: &Cells, mode: ExpenseImportMode) -> Result<()> {
        let account = if v["Kas"].is_empty() {
            self.ctx.default_cash_account_id.clone()
        } else {
            self.ctx
                .find_cash_account_by_name(&v["Kas"])
                .ok_or_else(invalid)?
                .id
                .clone()
        };
        let historical = mode == ExpenseImportMode::Historical;
        let amount = parse_rupiah_int(&v["Total"])?;
        let date = &v["Tanggal"];
        if date.is_empty() {
            return Err(invalid());
        }
        let id:String=self.tx.query_one(
            "INSERT INTO expenses(id, profile_id, cash_account_id, title, amount_rp, expense_date,
                 is_historical, source_channel) VALUES(gen_random_uuid()::text, $1, $2, $3, $4,
                 $5::text::date, $6, 'csv')
             RETURNING id",
            &[&self.ctx.profile_id,&account,&v["Biaya"],&amount,date,&historical])?.get(0);
        if !historical {
            self.debit(&account, amount, "expense", &id, date)?
        }
        Ok(())
    }

    fn material(&mut self, v: &Cells, batch: &str) -> Result<()> {
        let p = &self.ctx.profile_id;
        let unit = parse_unit(&v["Satuan"])?;
        let qty = if v["Stok"].is_empty() {
            0
        } else {
            convert_to_base_scaled(
                parse_scaled_decimal(&v["Stok"], QTY_SCALE)?,
                unit,
                unit.base_unit(),
            )?
        };
        let price = divide_scaled_price(
            parse_scaled_decimal(&v["Harga dasar"], PRICE_SCALE)?,
            unit.factor_to_base(),
        )?;
        let date = &v["Tanggal"];
        let id: String = self
            .tx
            .query_one(
                "INSERT INTO ingredients(id, profile_id, name, category, base_unit, stock_base,
                 base_unit_price_rp, latest_purchase_price_rp, base_price_effective_at)
                 VALUES(gen_random_uuid()::text, $1, $2, coalesce(nullif($3, ''), 'Bahan'), $4,
                 $5::bigint/1000.0, $6::bigint/10000.0, $6::bigint/10000.0, coalesce(nullif($7,
                 '')::date, current_date))
             RETURNING id",
                &[
                    p,
                    &v["Bahan"],
                    &v["Kategori"],
                    &unit.base_unit().as_str(),
                    &qty,
                    &price,
                    date,
                ],
            )?
            .get(0);
        self.tx.execute(
            "INSERT INTO ingredient_price_histories(id, profile_id, ingredient_id, price_kind,
                 unit_price_rp, source_channel, source_ref_id, base_price_version, effective_at,
                 approved_by) VALUES(gen_random_uuid()::text, $1, $2, 'base_hpp', $3::bigint/10000.0,
                 'csv', $4, 1, coalesce(nullif($5, '')::date, current_date), $6)",
            &[p,&id,&price,&batch,date,&self.owner])?;
        if qty > 0 {
            self.tx.execute(
                "INSERT INTO stock_movements(id, profile_id, ingredient_id, source_type, source_id,
                     qty_delta_base, occurred_at) VALUES(gen_random_uuid()::text, $1, $2, 'opening_stock',
                     $3, $4::bigint/1000.0, $5::text::date)",
                &[p,&id,&batch,&qty,date])?;
        }
        Ok(())
    }

    fn recipe(
        &mut self,
        v: &Cells,
        recipes: &mut HashMap<String, (String, i64, i64)>,
    ) -> Result<()> {
        let p = &self.ctx.profile_id;
        let name = &v["Menu"];
        let key = normalize_key(name);
        let portions = parse_scaled_decimal(&v["Porsi"], QTY_SCALE)?;
        let price = parse_rupiah_int(&v["Harga jual"])?;
        let ingredient = self
            .ctx
            .find_ingredient_by_name(&v["Bahan"])
            .ok_or_else(invalid)?;
        let qty = convert_to_base_scaled(
            parse_scaled_decimal(&v["Jumlah"], QTY_SCALE)?,
            parse_unit(&v["Satuan"])?,
            ingredient.base_unit,
        )?;
        let component = if let Some((id, n, rp)) = recipes.get(&key) {
            if (*n, *rp) != (portions, price) {
                return Err(invalid());
            }
            id.clone()
        } else {
            let id: String = self
                .tx
                .query_one(
                    "INSERT INTO recipe_components(id,profile_id,name,batch_portions)
                VALUES(gen_random_uuid()::text,$1,$2,$3::bigint/1000.0) RETURNING id",
                    &[p, name, &portions],
                )?
                .get(0);
            let menu: String = self
                .tx
                .query_one(
                    "INSERT INTO menu_items(id,profile_id,name,selling_price_rp)
                VALUES(gen_random_uuid()::text,$1,$2,$3) RETURNING id",
                    &[p, name, &price],
                )?
                .get(0);
            self.tx.execute(
                "INSERT INTO menu_compositions(id,profile_id,menu_item_id,recipe_component_id)
                VALUES(gen_random_uuid()::text,$1,$2,$3)",
                &[p, &menu, &id],
            )?;
            recipes.insert(key, (id.clone(), portions, price));
            id
        };
        self.tx.execute(
            "INSERT INTO recipe_lines(id,profile_id,recipe_component_id,ingredient_id,qty_base)
            VALUES(gen_random_uuid()::text,$1,$2,$3,$4::bigint/1000.0)",
            &[p, &component, &ingredient.id, &qty],
        )?;
        Ok(())
    }

    fn invoice(&mut self, v: &Cells, invoices: &mut HashMap<String, String>) -> Result<()> {
        let p = &self.ctx.profile_id;
        let number = &v["Nomor"];
        let key = normalize_key(number);
        let total = parse_rupiah_int(&v["Total"])?;
        let qty = parse_scaled_decimal(&v["Jumlah"], QTY_SCALE)?;
        let price = parse_rupiah_int(&v["Harga"])?;
        let id = if let Some(id) = invoices.get(&key) {
            self.tx.execute(
                "UPDATE invoices SET subtotal_rp=subtotal_rp+$3, tax_base_rp=tax_base_rp+$3,
                     total_rp=total_rp+$3
                 WHERE profile_id=$1
                 AND id=$2",
                &[p, id, &total],
            )?;
            id.clone()
        } else {
            let customer = normalize_key(&v["Pelanggan"]);
            let mut matches = self
                .ctx
                .partners
                .iter()
                .filter(|a| a.role != "supplier" && normalize_key(&a.name) == customer);
            let partner = matches.next().ok_or_else(invalid)?;
            if matches.next().is_some() || v["Tanggal"].is_empty() {
                return Err(invalid());
            }
            let status = match normalize_key(&v["Status"]).as_str() {
                "lunas" => "paid",
                "belum dibayar" => "unpaid",
                "draft" => "draft",
                "batal" => "cancelled",
                _ => return Err(invalid()),
            };
            let id:String=self.tx.query_one(
                "INSERT INTO invoices(id, profile_id, invoice_number, customer_id, status, issue_date,
                     subtotal_rp, tax_base_rp, total_rp, is_historical, source_channel)
                     VALUES(gen_random_uuid()::text, $1, $2, $3, $4, $5::text::date, $6, $6, $6, true, 'csv')
                 RETURNING id",
                &[p,number,&partner.id,&status,&v["Tanggal"],&total])?.get(0);
            invoices.insert(key, id.clone());
            id
        };
        self.tx.execute(
            "INSERT INTO invoice_lines(id, profile_id, invoice_id, item_name_snapshot, qty,
                 unit_price_rp, line_subtotal_rp, line_total_rp) VALUES(gen_random_uuid()::text, $1, $2,
                 $3, $4::bigint/1000.0, $5, $6, $6)",
            &[p,&id,&v["Item"],&qty,&price,&total])?;
        Ok(())
    }
}
