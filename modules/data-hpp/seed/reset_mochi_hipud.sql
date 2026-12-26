-- Scoped reset for demo profile only; leaves schema and other profiles untouched.

BEGIN;

DELETE FROM audit_logs WHERE profile_id = 'profile_mochi_hipud_demo';
DELETE FROM agent_plans WHERE profile_id = 'profile_mochi_hipud_demo';
DELETE FROM ocr_drafts WHERE profile_id = 'profile_mochi_hipud_demo';
DELETE FROM import_rows WHERE profile_id = 'profile_mochi_hipud_demo';
DELETE FROM import_batches WHERE profile_id = 'profile_mochi_hipud_demo';
DELETE FROM receipts WHERE profile_id = 'profile_mochi_hipud_demo';
DELETE FROM payments WHERE profile_id = 'profile_mochi_hipud_demo';
DELETE FROM invoice_lines WHERE profile_id = 'profile_mochi_hipud_demo';
DELETE FROM invoices WHERE profile_id = 'profile_mochi_hipud_demo';
DELETE FROM campaign_items WHERE profile_id = 'profile_mochi_hipud_demo';
DELETE FROM campaigns WHERE profile_id = 'profile_mochi_hipud_demo';
DELETE FROM purchase_lines WHERE profile_id = 'profile_mochi_hipud_demo';
DELETE FROM purchases WHERE profile_id = 'profile_mochi_hipud_demo';
DELETE FROM expenses WHERE profile_id = 'profile_mochi_hipud_demo';
DELETE FROM menu_price_histories WHERE profile_id = 'profile_mochi_hipud_demo';
DELETE FROM menu_compositions WHERE profile_id = 'profile_mochi_hipud_demo';
DELETE FROM menu_items WHERE profile_id = 'profile_mochi_hipud_demo';
DELETE FROM recipe_lines WHERE profile_id = 'profile_mochi_hipud_demo';
DELETE FROM recipe_components WHERE profile_id = 'profile_mochi_hipud_demo';
DELETE FROM stock_movements WHERE profile_id = 'profile_mochi_hipud_demo';
DELETE FROM ingredient_price_histories WHERE profile_id = 'profile_mochi_hipud_demo';
DELETE FROM ingredients WHERE profile_id = 'profile_mochi_hipud_demo';
DELETE FROM cash_movements WHERE profile_id = 'profile_mochi_hipud_demo';
DELETE FROM cash_accounts WHERE profile_id = 'profile_mochi_hipud_demo';
DELETE FROM partners WHERE profile_id = 'profile_mochi_hipud_demo';
DELETE FROM business_profiles WHERE id = 'profile_mochi_hipud_demo';
DELETE FROM users WHERE id = 'user_owner_mochi';

COMMIT;
