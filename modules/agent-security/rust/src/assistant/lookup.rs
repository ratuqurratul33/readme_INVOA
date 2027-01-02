//! Explicit directory queries stay on the server, including follow-up selections.
use super::*;
use crate::{agent::Candidate, tools::ToolRegistry};
use invoa_hpp_calculator::MenuHppRequest;

pub(super) async fn respond(
    pool: &PgPool,
    scope: &ProfileScope,
    prompt: &str,
) -> Result<Option<Reply>, StoreError> {
    let text = prompt.trim_end_matches('?').to_lowercase();
    let mut words = text.split_whitespace();
    if !matches!(
        words.next(),
        Some("cek" | "lihat" | "cari" | "daftar" | "tampilkan")
    ) {
        return Ok(None);
    }
    let Some(kind @ ("pelanggan" | "pemasok" | "menu" | "resep")) = words.next() else {
        return Ok(None);
    };
    let query = words.collect::<Vec<_>>().join(" ");
    let role = match kind {
        "pelanggan" => Some("customer"),
        "pemasok" => Some("supplier"),
        _ => None,
    };
    let registry = ToolRegistry::load()?;
    // Fetch one extra row so a truncated list is never presented as complete.
    let rows: Vec<(String, String, Option<i64>)> = if let Some(role) = role {
        registry.validate_call(
            "read_partners",
            &json!({"role":role,"query":query,"limit":9}),
        )?;
        sqlx::query_as(
            "SELECT id,name,NULL::bigint FROM partners
            WHERE profile_id=$1 AND is_active AND role IN ($3,'both')
            AND strpos(lower(name),$2)>0 ORDER BY lower(name)=$2 DESC,name,id LIMIT 9",
        )
        .bind(scope.profile_id())
        .bind(&query)
        .bind(role)
        .fetch_all(pool)
        .await?
    } else {
        registry.validate_call("read_recipes_menus", &json!({"query":query}))?;
        sqlx::query_as(
            "SELECT id,name,selling_price_rp::bigint FROM menu_items
            WHERE profile_id=$1 AND is_available AND strpos(lower(name),$2)>0
            ORDER BY lower(name)=$2 DESC,name,id LIMIT 9",
        )
        .bind(scope.profile_id())
        .bind(&query)
        .fetch_all(pool)
        .await?
    };
    let source = if role.is_some() {
        "partners"
    } else {
        "menu_items"
    };
    let answer = |answer| {
        Some(Reply::Answer {
            answer,
            sources: vec![source.into()],
        })
    };
    let Some((id, name, price)) = rows.first() else {
        return Ok(answer(format!(
            "Tidak ada {kind} aktif yang cocok. Coba cek ejaan namanya."
        )));
    };
    if rows.len() > 1 && rows[1].1.to_lowercase() == query {
        return Ok(Some(Reply::Clarify {
            question: format!(
                "Ada beberapa {kind} dengan nama yang sama. Periksa detailnya di Kelola Usaha sebelum melanjutkan."
            ),
            candidates: vec![],
        }));
    }
    if rows.len() > 1 && name.to_lowercase() != query {
        let question = if rows.len() > 8 {
            "Ada lebih dari 8 hasil. Pilih salah satu atau cari dengan nama yang lebih lengkap."
        } else {
            "Mana yang Anda maksud? Pilih lalu kirim untuk melihat detail."
        };
        return Ok(Some(Reply::Clarify {
            question: question.into(),
            candidates: rows
                .into_iter()
                .take(8)
                .map(|(id, name, price)| Candidate {
                    id,
                    label: format!("Cek {kind} {name}"),
                    meta: price.map(|p| format!("Rp{p}")),
                })
                .collect(),
        }));
    }
    if kind != "resep" {
        return Ok(answer(match price {
            Some(p) => format!("{name} · Harga jual Rp{p} per porsi."),
            None => format!("{name} terdaftar sebagai {kind} aktif."),
        }));
    }
    let recipe: Option<Json<MenuHppRequest>> = sqlx::query_scalar(include_str!("menu.sql"))
        .bind(scope.profile_id())
        .bind(id)
        .fetch_optional(pool)
        .await?;
    let Some(Json(menu)) = recipe else {
        return Ok(answer(format!(
            "Resep {name} belum lengkap atau bahannya tidak aktif."
        )));
    };
    let mut lines = vec![format!("Resep {}", menu.menu_name)];
    for part in menu.components {
        lines.push(format!(
            "{} untuk {} porsi ({} porsi per menu)",
            part.name, part.batch_portions, part.portions_per_menu
        ));
        for line in part.lines {
            if let Some(item) = menu.ingredients.iter().find(|i| i.id == line.ingredient_id) {
                lines.push(format!(
                    "• {} {} {}",
                    item.name,
                    line.qty,
                    line.unit.as_str()
                ));
            }
        }
    }
    Ok(Some(Reply::Answer {
        answer: lines.join("\n"),
        sources: vec![
            "menu_items".into(),
            "recipe_lines".into(),
            "ingredients".into(),
        ],
    }))
}
