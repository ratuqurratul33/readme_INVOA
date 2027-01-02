-- Only issue complete recipes. Keep quantities in PostgreSQL NUMERIC to avoid
-- changing ingredient usage through floating-point conversion.
WITH parts AS (
    SELECT r.id, r.batch_portions, c.portions_per_menu, r.is_active
    FROM menu_compositions c JOIN recipe_components r
      ON (r.profile_id,r.id)=(c.profile_id,c.recipe_component_id)
    WHERE c.profile_id=$1 AND c.menu_item_id=$2
    FOR SHARE OF c,r
), lines AS (
    SELECT p.id,l.ingredient_id,l.qty_base*p.portions_per_menu*$3::bigint AS numerator,
           p.batch_portions AS denominator
    FROM parts p JOIN recipe_lines l ON l.recipe_component_id=p.id AND l.profile_id=$1
    FOR SHARE OF l
), usage AS (
    SELECT ingredient_id, sum(numerator/denominator) AS qty FROM lines GROUP BY ingredient_id
)
SELECT i.id, i.name, i.base_unit, trim_scale(u.qty)::text AS qty,
       i.is_active AND i.stock_base>=u.qty AS available,
       NOT EXISTS (SELECT FROM parts p WHERE NOT p.is_active OR NOT EXISTS
                   (SELECT FROM lines l WHERE l.id=p.id))
       AND NOT EXISTS (SELECT FROM lines WHERE mod(numerator*1000,denominator)<>0) AS complete
FROM usage u JOIN ingredients i ON i.id=u.ingredient_id AND i.profile_id=$1
ORDER BY i.id FOR UPDATE OF i
