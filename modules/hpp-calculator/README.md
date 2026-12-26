# INVOA HPP Calculator (Modul Raka, Issue #6)

Crate Rust deterministik (`invoa-hpp-calculator`, edition `2024`) untuk normalisasi satuan, perhitungan biaya batch, HPP per porsi, food cost, margin kotor, dampak diskon campaign, dan simulasi harga tanpa mengubah harga dasar HPP aktif (`BR-08`, `BR-09`, `BR-10`, `BR-11`).

## Struktur Modul

- `src/error.rs`: `ErrorCode` (`SCREAMING_SNAKE_CASE`) dan `CalculationError`.
- `src/units.rs`: `BaseUnit`, `Unit`, `QTY_SCALE`, `PRICE_SCALE`, konversi satuan, dan kalkulasi harga per unit dasar fixed-point `i128`.
- `src/models.rs`: kontrak struct input/output (`MenuHppRequest`, `MenuHppReport`, `SimulateHppToolInput` kompatibel PR `#17`).
- `src/hpp.rs`: engine `calculate_menu_hpp` dan `apply_tool_input`.
- `tests/acceptance_mochi_hipud.rs`: uji penerimaan end-to-end memakai skenario Mochi Hipud.
- `contracts/hpp-calculator-contract.md`: spesifikasi JSON, aturan pembulatan, kode error, dan hitungan manual pembanding.
- `.github/workflows/ci.yml`: template workflow CI (disimpan di folder modul, selaras konvensi PR `#17`).

## Menjalankan Uji Lokal / Docker

```powershell
# Lokal (jika toolchain Rust tidak diblokir OS)
cd modules/hpp-calculator
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test

# Via Docker Linux (direkomendasikan pada Windows dengan Smart App Control)
docker run --rm -v "${PWD}/modules/hpp-calculator:/work" -v invoa-cargo-registry:/usr/local/cargo/registry -v invoa-hpp-target:/tmp/target -e CARGO_TARGET_DIR=/tmp/target -w /work rust:latest sh -c "rustup component add rustfmt clippy && cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test"
```

## Serah Terima Tim

- **Ke Ratu (`ratuqurratul33`):** panggil `invoa_hpp_calculator::calculate_menu_hpp` dari endpoint backend Rust (mis. usulan route `/api/menus/:id/hpp` dan `/api/agent/drafts`).
- **Ke Rizkia (`luminariadev`):** gunakan `apply_tool_input` untuk meneruskan argumen tool `simulate_hpp_food_cost` dari `modules/agent-security/contracts/tools.json`.
- **Ke Salma:** rujuk `contracts/hpp-calculator-contract.md` untuk membedakan `active`, `simulated`, dan `discounted_active` pada halaman Menu & HPP.
