package survarium.player
{
   import flash.display.DisplayObject;
   import flash.display.DisplayObjectContainer;
   import flash.display.Bitmap;
   import flash.display.Sprite;
   import flash.geom.Rectangle;
   import survarium.Util;
   import survarium.data.LocalizationData;
   import survarium.data.PropertiesDescriptor;
   import survarium.item.ArmourSet;
   import survarium.item.ModificationRolls;

   // The mark of the armour set the kit wears whole when it has a bonus (docs/notes/set-bonuses.md):
   // 0.69d0's helmet and body armour slot icons, the helmet over the vest (SetBonusMark), in the
   // modifier icons' colour, in the kit panel's free room left of the helmet. Its tooltip is an
   // item card titled "Set bonus (total)" with the bonus's lines (WeightTip: the modifier icon, the
   // property's name, the value in its colour). Nothing for a kit in no whole set or in a set of no
   // bonus. The kit's numbers have the bonus already (the server's sum).
   public final class KitSetBonus implements IEffectRows
   {
      // The mark's size.
      private static const ICON:Number = 56;
      private var _view:Sprite = new Sprite();
      private var _tip:WeightTip = new WeightTip();
      private var _lines:Array = [];

      // `panel`: the kit panel; `head`: its helmet's cell; `left`: where its cells start on the
      // left. The mark is centred in the room between them, on the helmet's row; its tooltip over it.
      public function KitSetBonus(panel:DisplayObjectContainer, head:DisplayObject, left:Number)
      {
         var row:Rectangle = head.getBounds(panel);
         var icon:Bitmap = new Bitmap(new SetBonusMark(),"auto",true);
         icon.width = icon.height = ICON;
         icon.transform.colorTransform = WeightTipRenderer.iconTint();
         _tip.graphics.beginFill(0,0.01);
         _tip.graphics.drawRect(0,0,ICON,ICON);
         _tip.graphics.endFill();
         _view.addChild(icon);
         _view.addChild(_tip);
         _view.name = "setBonus";
         _view.x = Math.round(left + (row.left - left - ICON) / 2);
         _view.y = Math.round(row.top + (row.height - ICON) / 2);
         _view.visible = false;
         // Over the cells' own container, under what the panel puts over it (the ammunition's list).
         var cells:DisplayObject = head;
         while(cells.parent != panel) cells = cells.parent;
         panel.addChildAt(_view,panel.getChildIndex(cells) + 1);
         _tip.validateNow();
      }

      // The kit's whole set, null for none.
      public function showWorn(worn:Array) : void
      {
         var set:ArmourSet = ArmourSet.whole(worn);
         _lines = set != null ? set.lines : [];
         _view.visible = _lines.length > 0;
         _tip.updateEffects(_view.visible ? this : null);
      }

      public function get title() : String
      {
         return LocalizationData.getName("st_srp_armour_set_bonus_total");
      }

      public function get titleValue() : String
      {
         return null;
      }

      public function get titleStyle() : String
      {
         return null;
      }

      // A line a bonus, as an item's card has it: its modifier icon, the property's name, the value
      // green a gain, red a loss (a set's line rolls nothing).
      public function rows() : Array
      {
         var properties:PropertiesDescriptor = PropertiesDescriptor.getPropertiesDescriptor("properties");
         var rows:Array = [];
         for each(var line:Object in properties != null ? _lines : [])
         {
            var description:Object = properties.getPropertyDescription(line.prop);
            if(description == null) continue;
            rows.push({icon:line.icon,label:description.prop_name,value:Util.styledChar(ModificationRolls.format(description,line.value),ModificationRolls.plainStyle(description,line.value))});
         }
         return rows;
      }
   }
}
