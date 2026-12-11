package survarium.item
{
   import flash.display.DisplayObject;
   import flash.display.DisplayObjectContainer;
   import flash.display.MovieClip;
   import flash.display.Sprite;
   import flash.events.Event;
   import flash.geom.Point;
   import flash.geom.Rectangle;
   import survarium.buttons.ModificatorListRenderer;
   import survarium.controls.ItemInfoRenderer;
   import survarium.data.IconContainer;
   import survarium.data.LocalizationData;
   import survarium.data.PropertiesDescriptor;

   // What an item can roll, beside the modification (reroll) and upgrade (craft) windows
   // (docs/notes/possible-bonuses.md): the item card's frame and heading (ItemInfoRenderer's skin,
   // as the weight tooltip takes them) over the windows' own modifier rows, a row a kind the item
   // can roll: its icon, its name and its three values (the best gold, the item's own white in
   // brackets), a group of properties at a time (ModificationRolls.kindsOf), a gap between groups.
   // The kind of the modifier hovered or offered is selected (select). No mouse: it shows, it
   // takes nothing. Drawn in the item cards' layer, above every window (the inventory's
   // too), as the item card beside the window is.
   public class PossibleModifiers extends Sprite
   {

      // The layer it is drawn in: LobbyMenu's item cards' (_cards), above every window.
      public static var layer:DisplayObjectContainer;

      // The card's skin until its timeline has filled it (native timelines fill nested fields on
      // their first frames; a hidden one's were never filled in the game: so the panel waits at alpha
      // 0, never hidden, until it takes the skin's parts; WeightTipRenderer waits so too).
      private var _skin:ItemInfoRenderer;

      private var _background:MovieClip;

      private var _body:MovieClip;

      private var _heading:MovieClip;

      private var _rows:Array = [];

      // Where it is shown: {window, top} (show), null while hidden.
      private var _at:Object;

      // The space above and below the heading's text, as the weight tooltip's.
      private static const GAP:Number = 3;

      // The space between two groups of rows (BonusGroup: the owner 2026-12-07, "sort them by type").
      private static const GROUP_GAP:Number = 8;

      public function PossibleModifiers()
      {
         super();
         alpha = 0;
         mouseEnabled = mouseChildren = false;
         this._skin = ItemInfoRenderer.warningSkin();
         addChild(this._skin);
         layer.addChild(this);
         addEventListener(Event.ENTER_FRAME,this.takeSkin);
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
               label:description.prop_name + ": " + ModificationRolls.steps(description,kind.values,held[kind.prop_id] !== undefined ? held[kind.prop_id] : NaN),
               propId:kind.prop_id,
               group:kind.group
            };
            row.validateNow();
            this._rows.push(row);
         }
         this.place();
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

      // Shown right of `window` (left of it when the screen has no room there), at the given
      // y in the window frame's parent, keeping its bottom within the window; nothing for an item that rolls nothing.
      public function show(window:DisplayObject, top:Number) : void
      {
         this._at = {
            window:window,
            top:top
         };
         this.place();
      }

      public function hide() : void
      {
         this._at = null;
         this.place();
      }

      // Gone with its window.
      public function dispose() : void
      {
         removeEventListener(Event.ENTER_FRAME,this.takeSkin);
         if(parent)
         {
            parent.removeChild(this);
         }
      }

      // The card's frame, body and heading, once the skin's timeline has filled them.
      private function takeSkin(e:Event) : void
      {
         if(this._skin.background == null || this._skin.topBlackContainer == null || this._skin.criticalSeparator == null || this._skin.criticalSeparator.textField == null)
         {
            return;
         }
         removeEventListener(Event.ENTER_FRAME,this.takeSkin);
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
         alpha = 1;
         this.place();
      }

      // Laid out and placed where show put it, or hidden; while it waits for the skin it stays
      // as it is (alpha 0).
      private function place() : void
      {
         if(this._skin != null)
         {
            return;
         }
         visible = this._at != null && this._rows.length > 0;
         if(!visible)
         {
            return;
         }
         this.layOut();
         var bounds:Rectangle = this._at.window.getBounds(layer);
         var right:Number = layer.globalToLocal(new Point(layer.stage.stageWidth,0)).x;
         var w:Number = this._background.width;
         this.x = bounds.right + 3 + w <= right ? bounds.right + 3 : bounds.left - 3 - w;
         var anchor:Point = this._at.window.parent.localToGlobal(new Point(0,this._at.top));
         this.y = Math.max(bounds.top,Math.min(layer.globalToLocal(anchor).y,bounds.bottom - this._background.height));
         layer.addChild(this);
      }

      // The card's frame, body and heading around the rows, as the weight tooltip lays its out.
      private function layOut() : void
      {
         var w:Number = this._heading.width + 12;
         this._heading.y = 2 + GAP - this._heading.textField.y;
         var y:Number = 2 + GAP + this._heading.textField.textHeight + 4 + GAP;
         var row:ModificatorListRenderer;
         var group:* = undefined;
         for each(row in this._rows)
         {
            if(group !== undefined && row.data.group != group)
            {
               y += GROUP_GAP;
            }
            group = row.data.group;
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
      }
   }
}
