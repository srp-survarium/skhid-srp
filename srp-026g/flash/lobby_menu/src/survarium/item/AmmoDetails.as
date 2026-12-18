package survarium.item
{
   import survarium.constants.SuperCategory;
   import survarium.Util;
   import survarium.data.LocalizationData;
   import survarium.data.PropertiesDescriptor;

   // An ammo card's stats as detail rows (ItemDetailsView), the card's own lines
   // (ammo-cards-1.json, ammo.tsv's cards): labelled by their ui_properties names.
   public final class AmmoDetails
   {
      // [prop_id, the value's text (a dictionary format, %1$s the number; null: none; BONUS: a
      // share as the rolls of the same property show it, "+40%"), the better direction], in the
      // card's order. Only some rounds have 164, 176, 165, 192 and 191: 192 wall penetration and
      // 191 chambering speed, the round's own bonuses (round-bonuses.md), are the weapons' and the
      // gloves' roll properties, in the same units.
      private static const BONUS:String = "bonus";
      private static const ROWS:Array = [[21,"st_srp_unit_percent","higher"],[22,"st_srp_unit_percent","higher"],
         [163,"st_srp_unit_mps","higher"],[164,"st_srp_unit_percent","higher"],
         [204,"st_srp_unit_percent","higher"],[205,"st_srp_unit_percent","higher"],[176,"st_srp_unit_percent","higher"],
         [165,null,"neutral"],[192,BONUS,"higher"],[191,BONUS,"higher"],[16,null,"higher"],[15,"st_srp_unit_kg","lower"]];
      private var values:Object;
      public function AmmoDetails(data:Object) { values = data; }
      public static function read(item:Object) : AmmoDetails
      {
         if(item == null || ItemFactory.getCategory(item.category) != SuperCategory.AMMO || !(item.properties is Array)) return null;
         var data:Object = {};
         for each(var prop:Object in item.properties)
         {
            var n:Number = ModificationRolls.value(prop);
            if(isFinite(n)) data[prop.prop_id] = n;
         }
         return new AmmoDetails(data);
      }
      private function has(id:int) : Boolean { return values[id] !== undefined; }
      private static function text(n:Number, unit:String) : String
      {
         if(unit == BONUS) return Util.signedPercent(n);
         var number:String = Util.fixed(n,2);
         return unit == null ? number : LocalizationData.format(unit,number);
      }
      // `other`: the compared round's details; a row only it has shows a dash here, so the
      // rows stay aligned.
      public function rows(expanded:Boolean, other:AmmoDetails = null) : Array
      {
         var names:PropertiesDescriptor = PropertiesDescriptor.getPropertiesDescriptor("properties");
         var result:Array = [{kind:"heading",text:LocalizationData.getName("st_srp_ammo_stats")}];
         for each(var row:Array in ROWS)
         {
            var id:int = row[0];
            var label:String = names.getPropertyDescription(id).prop_name;
            if(!has(id))
            {
               if(other != null && other.has(id)) result.push({kind:"stat",id:id,label:label,value:"–",comparison:{kind:"neutral"}});
               continue;
            }
            var n:Number = values[id];
            result.push({kind:"stat",id:id,label:label,value:text(n,row[1]),
               comparison:row[2] == "neutral" ? {kind:"neutral"} : {kind:row[2],value:n}});
         }
         return result;
      }
   }
}
