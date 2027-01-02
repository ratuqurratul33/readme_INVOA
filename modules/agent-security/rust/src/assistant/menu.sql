-- One snapshot, including all recipe components. Inactive inputs invalidate the whole menu.
WITH parts AS (
 SELECT r.id,r.name,r.batch_portions,c.portions_per_menu,r.is_active
 FROM menu_compositions c JOIN recipe_components r
 ON (r.profile_id,r.id)=(c.profile_id,c.recipe_component_id)
 WHERE c.profile_id=$1 AND c.menu_item_id=$2
), items AS (
 SELECT l.recipe_component_id,l.qty_base,i.id,i.name,i.base_unit,i.base_unit_price_rp,i.is_active
 FROM recipe_lines l JOIN ingredients i ON (i.profile_id,i.id)=(l.profile_id,l.ingredient_id)
 WHERE l.profile_id=$1 AND l.recipe_component_id IN (SELECT id FROM parts)
)
SELECT jsonb_build_object('menu_id',m.id,'menu_name',m.name,'selling_price_rp',m.selling_price_rp,
 'packaging_cost_rp',m.packaging_cost_rp,'direct_other_cost_rp',m.direct_other_cost_rp,
 'ingredients',(SELECT jsonb_agg(DISTINCT jsonb_build_object('id',id,'name',name,
      'base_unit',base_unit,'base_unit_price_rp',base_unit_price_rp)) FROM items),
 'components',(SELECT jsonb_agg(jsonb_build_object('id',p.id,'name',p.name,
      'batch_portions',p.batch_portions,'portions_per_menu',p.portions_per_menu,
      'lines',(SELECT jsonb_agg(jsonb_build_object('ingredient_id',id,'qty',qty_base,'unit',base_unit))
               FROM items WHERE recipe_component_id=p.id))) FROM parts p))
FROM menu_items m WHERE m.profile_id=$1 AND m.id=$2 AND m.is_available
 AND EXISTS (SELECT FROM parts)
 AND NOT EXISTS (SELECT FROM parts p WHERE NOT p.is_active
                 OR NOT EXISTS (SELECT FROM items WHERE recipe_component_id=p.id))
 AND NOT EXISTS (SELECT FROM items WHERE NOT is_active)
