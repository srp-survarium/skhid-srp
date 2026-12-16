package survarium.player
{
   import flash.display.Sprite;
   import flash.text.TextField;
   import flash.text.TextFormat;
   import survarium.data.LocalizationData;
   import survarium.data.PropertiesDescriptor;
   import survarium.data.Sets;
   import survarium.item.ModificationRolls;

   // Both the item's own card and the kit's detail use the same ordering
   // and the same slot coverage rules as the existing set calculation.
   public final class ArmourSummary extends Sprite
   {
      public static const WIDTH:int = 246;
      private static const GOLD:uint = 0xe9c384;
      private static const GREEN:uint = 0xa8ce78;
      private static const MUTED:uint = 0xaaa9a1;

      public function ArmourSummary(progress:ArmourProgress)
      {
         name = "armourSummary";
         mouseEnabled = mouseChildren = false;
         var full:Boolean = progress.complete;
         var caption:String = LocalizationData.getName(Sets.label[progress.key]);
         label(caption,10,5,170,17,GOLD);
         label(progress.fraction,177,5,59,17,full ? GREEN : GOLD,"right");
         var pictures:Sprite = progress.icons(WIDTH - 18);
         pictures.x = Math.round((WIDTH - pictures.width)/2 - pictures.getBounds(pictures).left);
         pictures.y = 32;
         addChild(pictures);
         var y:int = pictures.y + pictures.height + 3;
         var lines:Array = progress.lines;
         if(lines.length)
         {
            var properties:PropertiesDescriptor = PropertiesDescriptor.getPropertiesDescriptor("properties");
            var ink:uint = full ? GREEN : MUTED;
            label(LocalizationData.getName("st_srp_armour_set_bonus"),10,y+5,226,16,ink);
            y += 28;
            for each(var line:Object in lines)
            {
               var prop:Object = properties ? properties.getPropertyDescription(line.prop) : null;
               if(!prop) continue;
               var value:String = ModificationRolls.format(prop,line.value);
               var amount:TextField = label(value,151,y,85,15,ink,"right");
               label(prop.prop_name,10,y,219 - amount.textWidth,15,full ? 0xe5e4dc : MUTED);
               y += 21;
            }
         }
         graphics.lineStyle(1,0x806848,.75);
         graphics.moveTo(8,0);
         graphics.lineTo(WIDTH-8,0);
         graphics.lineStyle();
         graphics.beginFill(0x101211);
         graphics.drawRect(0,0,WIDTH,y+7);
         graphics.endFill();
      }

      private function label(value:String, left:int, top:int, width:int, size:int, colour:uint, align:String="left") : TextField
      {
         var field:TextField = new TextField();
         field.x = left;
         field.y = top;
         field.width = width;
         field.height = 24;
         field.selectable = false;
         field.text = value;
         do
         {
            field.setTextFormat(new TextFormat("Calibri",size,colour,true,null,null,null,null,align));
         } while(field.textWidth > width-4 && --size >= 10);
         addChild(field);
         return field;
      }
   }
}
