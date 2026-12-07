package survarium.player
{
   import flash.display.DisplayObject;
   import flash.display.DisplayObjectContainer;
   import flash.display.Sprite;
   import flash.geom.Rectangle;
   import flash.text.TextField;
   import flash.text.TextFieldAutoSize;
   import flash.text.TextFormat;
   import survarium.buttons.ModificatorListRenderer;
   import survarium.data.IconContainer;
   import survarium.data.PropertiesDescriptor;
   import survarium.item.ArmourSet;
   import survarium.item.ModificationRolls;

   // The bonus of the armour set the kit wears whole (docs/notes/set-bonuses.md), in the kit
   // panel's free room right of the helmet's row (from the mask's cell to the cells' right side):
   // a line a bonus as an item's card has it (its modifier icon, the property's name, the value in
   // its colour), the icon and the value side by side, the name under them. Nothing for a kit in no
   // whole set or in a set of no bonus. The kit's numbers have the bonus already (the server's sum).
   public final class KitSetBonus
   {
      // The card's row icon: the atlas's 38 px icon at the row's scale (SrvModifierLabeledRenderer).
      private static const ATLAS:Number = 38;
      private static const ICON:Number = ATLAS * 0.806;
      // Between the cells and the room (each side), an icon and its value, and one line and the next.
      private static const GAP:Number = 6;
      private var _view:Sprite = new Sprite();
      private var _room:Rectangle;
      private var _font:TextField;

      // `panel`: the kit panel; `head`, `mask`: its helmet's and mask's cells; `right`: where its
      // cells end on the right; `font`: a field of the panel whose font the lines take.
      public function KitSetBonus(panel:DisplayObjectContainer, head:DisplayObject, mask:DisplayObject, right:Number, font:TextField)
      {
         var row:Rectangle = head.getBounds(panel);
         var left:Number = mask.getBounds(panel).right + GAP;
         _room = new Rectangle(left,row.y,right - GAP - left,row.height);
         _font = font;
         _view.name = "setBonus";
         _view.mouseEnabled = _view.mouseChildren = false;
         _view.visible = false;
         // Over the cells' own container, under what the panel puts over it (the ammunition's list).
         var cells:DisplayObject = head;
         while(cells.parent != panel) cells = cells.parent;
         panel.addChildAt(_view,panel.getChildIndex(cells) + 1);
      }

      // The kit's whole set, null for none.
      public function show(set:ArmourSet) : void
      {
         while(_view.numChildren > 0) _view.removeChildAt(0);
         _view.scaleX = _view.scaleY = 1;
         var properties:PropertiesDescriptor = PropertiesDescriptor.getPropertiesDescriptor("properties");
         var icons:IconContainer = IconContainer.getInstance("modifiers");
         var y:Number = 0;
         for each(var line:Object in set != null && properties != null && icons != null ? set.lines : [])
         {
            var description:Object = properties.getPropertyDescription(line.prop);
            if(description == null) continue;
            if(y > 0) y += GAP;
            var icon:Sprite = icons.getIcon(line.icon);
            icon.scaleX = icon.scaleY = ICON / ATLAS;
            icon.y = y;
            _view.addChild(icon);
            var value:TextField = field(ModificationRolls.format(description,line.value),ModificatorListRenderer.colour(ModificationRolls.plainStyle(description,line.value)),false);
            value.x = ICON + GAP / 2;
            value.y = y + (ICON - value.height) / 2;
            _view.addChild(value);
            var name:TextField = field(description.prop_name,ModificatorListRenderer.colour("white"),true);
            name.y = y + ICON;
            _view.addChild(name);
            y = name.y + name.height;
         }
         _view.visible = _view.numChildren > 0;
         if(!_view.visible) return;
         // A long language's names narrowed with the lines, never past the room; centred on the row.
         var fit:Number = Math.min(1,_room.height / _view.height);
         _view.scaleX = _view.scaleY = fit;
         _view.x = _room.x;
         _view.y = Math.round(_room.y + (_room.height - _view.height) / 2);
      }

      // A line's text in the panel's font, in `colour` (#rrggbb): on one line, or `wrap`ped to the room.
      private function field(text:String, colour:String, wrap:Boolean) : TextField
      {
         var out:TextField = new TextField();
         out.embedFonts = _font.embedFonts;
         out.antiAliasType = _font.antiAliasType;
         var format:TextFormat = _font.length > 0 ? _font.getTextFormat(0,_font.length) : _font.defaultTextFormat;
         format.color = uint("0x" + colour.replace("#",""));
         format.align = "left";
         out.defaultTextFormat = format;
         out.selectable = false;
         out.mouseEnabled = false;
         out.multiline = wrap;
         out.wordWrap = wrap;
         if(wrap) out.width = _room.width;
         out.autoSize = TextFieldAutoSize.LEFT;
         out.text = text;
         return out;
      }
   }
}
