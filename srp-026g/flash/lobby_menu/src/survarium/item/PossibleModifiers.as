package survarium.item
{
   import flash.display.MovieClip;
   import flash.display.Sprite;
   import survarium.buttons.ModificatorListRenderer;
   import survarium.controls.ItemInfoRenderer;
   import survarium.data.IconContainer;
   import survarium.data.LocalizationData;
   import survarium.data.PropertiesDescriptor;

   // What an item can roll, beside the modification (reroll) and upgrade (craft) windows
   // (docs/notes/possible-bonuses.md): the item card's frame and heading (ItemInfoRenderer's skin,
   // as the weight tooltip takes them) over the windows' own modifier rows, a row a kind the item
   // can roll: its icon, its name and its five values (the best gold, the item's own white in
   // brackets). The kind of the modifier hovered or offered is selected (select). No mouse: it
   // shows, it takes nothing.
   public class PossibleModifiers extends Sprite
   {

      // The card's skin, made with the window so its timeline has filled it when the panel shows
      // (native timelines fill nested fields on their first frame: WeightTipRenderer).
      private var _skin:ItemInfoRenderer;

      private var _background:MovieClip;

      private var _body:MovieClip;

      private var _heading:MovieClip;

      private var _rows:Array = [];

      // The space above and below the heading's text, as the weight tooltip's.
      private static const GAP:Number = 3;

      public function PossibleModifiers()
      {
         super();
         visible = false;
         mouseEnabled = mouseChildren = false;
         this._skin = ItemInfoRenderer.warningSkin();
         this._skin.visible = false;
         addChild(this._skin);
      }

      // The item ({dictId, modifiers}) whose kinds the rows show; none for null or an item that
      // rolls nothing.
      public function set item(value:Object) : void
      {
         var row:ModificatorListRenderer;
         for each(row in this._rows)
         {
            removeChild(row);
         }
         this._rows = [];
         var descriptor:PropertiesDescriptor = PropertiesDescriptor.getPropertiesDescriptor("properties");
         var icons:IconContainer = IconContainer.getInstance("modifiers");
         var held:Object = heldOf(value);
         var kind:Object;
         var description:Object;
         for each(kind in value ? ModificationRolls.kindsOf(value.dictId) : [])
         {
            description = descriptor.getPropertyDescription(kind.prop_id);
            row = new SrvModifierLabeledRendererSlectable();
            addChild(row);
            row.validateNow();
            row.data = {
               icon:icons.getIcon(kind.icon),
               label:description.prop_name + ": " + ModificationRolls.steps(description,kind.prop_id,held[kind.prop_id] !== undefined ? held[kind.prop_id] : NaN),
               propId:kind.prop_id
            };
            row.validateNow();
            this._rows.push(row);
         }
         if(this._rows.length == 0)
         {
            visible = false;
         }
      }

      // The values of the item's own modifications by property (not its defaults', not defects).
      private static function heldOf(item:Object) : Object
      {
         var held:Object = {};
         var modifier:Object;
         var prop:Object;
         for each(modifier in item && item.modifiers ? item.modifiers : [])
         {
            if(modifier.isDefault || modifier.state)
            {
               continue;
            }
            for each(prop in modifier.props)
            {
               held[prop.prop_id] = ModificationRolls.value(prop);
            }
         }
         return held;
      }

      // The row of the kind of property `propId` selected, no other (none for undefined).
      public function select(propId:*) : void
      {
         var row:ModificatorListRenderer;
         for each(row in this._rows)
         {
            row.selected = propId !== undefined && row.data.propId == propId;
         }
      }

      // Shown with its left edge at x, as high as `top` but its bottom not below `bottom` (in its
      // parent's units); nothing for an item that rolls nothing.
      public function show(x:Number, top:Number, bottom:Number) : void
      {
         if(this._rows.length == 0 || !this.layOut())
         {
            visible = false;
            return;
         }
         this.x = x;
         this.y = Math.max(0,Math.min(top,bottom - this._background.height));
         visible = true;
      }

      public function hide() : void
      {
         visible = false;
      }

      // The card's frame, body and heading around the rows, as the weight tooltip lays its out;
      // false while the skin's timeline has not filled it yet.
      private function layOut() : Boolean
      {
         if(this._skin != null)
         {
            if(this._skin.background == null || this._skin.topBlackContainer == null || this._skin.criticalSeparator == null || this._skin.criticalSeparator.textField == null)
            {
               return false;
            }
            this._background = this._skin.background;
            this._body = this._skin.topBlackContainer;
            this._heading = this._skin.criticalSeparator;
            addChildAt(this._background,0);
            addChildAt(this._body,1);
            addChildAt(this._heading,2);
            removeChild(this._skin);
            this._skin = null;
            // The card hides its defects' separator (ItemInfoRenderer.configUI); here it is the heading.
            this._heading.visible = true;
            this._heading.textField.text = LocalizationData.getName("st_srp_possible_modifiers");
         }
         var w:Number = this._heading.width + 12;
         this._heading.y = 2 + GAP - this._heading.textField.y;
         var y:Number = 2 + GAP + this._heading.textField.textHeight + 4 + GAP;
         var row:ModificatorListRenderer;
         for each(row in this._rows)
         {
            row.x = 8;
            row.y = y;
            y += row.getRect(row).height;
            w = Math.max(w,row.x + row.textFieldLabel.x + row.textFieldLabel.textWidth + 12);
         }
         this._background.x = this._background.y = 0;
         this._background.width = Math.ceil(w);
         this._background.height = Math.ceil(y + 6);
         this._body.x = this._body.y = 2;
         this._body.width = this._background.width - 4;
         this._body.height = this._background.height - 4;
         this._heading.x = (this._background.width - this._heading.width) / 2;
         return true;
      }
   }
}
