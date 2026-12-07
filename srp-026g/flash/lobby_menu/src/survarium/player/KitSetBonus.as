package survarium.player
{
   import flash.display.DisplayObject;
   import flash.display.DisplayObjectContainer;
   import flash.display.Bitmap;
   import flash.display.Sprite;
   import flash.geom.Rectangle;
   import flash.text.TextField;
   import flash.text.TextFieldAutoSize;
   import flash.text.TextFormat;
   import survarium.Util;
   import survarium.data.LocalizationData;
   import survarium.data.PropertiesDescriptor;
   import survarium.item.ArmourSet;
   import survarium.item.ModificationRolls;

   // The mark of the armour set the kit wears whole when it has a bonus (docs/notes/set-bonuses.md):
   // 0.69d0's helmet and body armour slot icons, the helmet over the vest (SetBonusMark), in the
   // modifier icons' colour, "Set bonus" under it, in the kit panel's
   // free room left of the helmet. Its tooltip is an item card titled "Set bonus (total)" with the
   // bonus's lines (WeightTip: the modifier icon, the property's name, the value in its colour).
   // Nothing for a kit in no whole set or in a set of no bonus. The kit's numbers have the bonus
   // already (the server's sum).
   public final class KitSetBonus implements IEffectRows
   {
      // The mark's size, and the space between it and its word.
      private static const ICON:Number = 48;
      private static const GAP:Number = 4;
      private var _view:Sprite = new Sprite();
      private var _tip:WeightTip = new WeightTip();
      private var _lines:Array = [];
      private var _word:TextField = new TextField();
      // The helmet's cell in the panel, and the room's width left of it.
      private var _row:Rectangle;
      private var _room:Number;

      // `panel`: the kit panel; `head`: its helmet's cell; `left`: where its cells start on the
      // left; `font`: a field of the panel whose font the word takes.
      public function KitSetBonus(panel:DisplayObjectContainer, head:DisplayObject, left:Number, font:TextField)
      {
         _row = head.getBounds(panel);
         _room = _row.left - left - 2 * GAP;
         var icon:Bitmap = new Bitmap(new SetBonusMark(),"auto",true);
         icon.width = icon.height = ICON;
         icon.transform.colorTransform = WeightTipRenderer.iconTint();
         icon.x = (_room - ICON) / 2;
         _word.embedFonts = font.embedFonts;
         _word.antiAliasType = font.antiAliasType;
         var format:TextFormat = font.length > 0 ? font.getTextFormat(0,font.length) : font.defaultTextFormat;
         format.color = 0x8C9593;
         _word.defaultTextFormat = format;
         _word.selectable = _word.mouseEnabled = false;
         _word.autoSize = TextFieldAutoSize.LEFT;
         _word.name = "word";
         _word.y = ICON + GAP;
         _view.addChild(icon);
         _view.addChild(_word);
         _view.addChild(_tip);
         _view.name = "setBonus";
         _view.x = Math.round(left + GAP);
         _view.visible = false;
         // Over the cells' own container, under what the panel puts over it (the ammunition's list).
         var cells:DisplayObject = head;
         while(cells.parent != panel) cells = cells.parent;
         panel.addChildAt(_view,panel.getChildIndex(cells) + 1);
         _tip.validateNow();
      }

      // The kit's whole set, null for none.
      public function show(set:ArmourSet) : void
      {
         _lines = set != null ? set.lines : [];
         _view.visible = _lines.length > 0;
         if(_view.visible) layout();
         _tip.updateEffects(_view.visible ? this : null);
      }

      // The word in the language shown, narrowed to the room in a long one; the mark and its word
      // centred in the room and on the helmet's row, the tooltip over both.
      private function layout() : void
      {
         _word.scaleX = _word.scaleY = 1;
         _word.text = LocalizationData.getName("st_srp_armour_set_bonus");
         if(_word.width > _room) _word.scaleX = _word.scaleY = _room / _word.width;
         _word.x = (_room - _word.width) / 2;
         var height:Number = _word.y + _word.height;
         _tip.graphics.clear();
         _tip.graphics.beginFill(0,0.01);
         _tip.graphics.drawRect(0,0,_room,height);
         _tip.graphics.endFill();
         _view.y = Math.round(_row.top + (_row.height - height) / 2);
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
