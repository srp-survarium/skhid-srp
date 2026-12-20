package survarium.range
{
   import flash.display.DisplayObject;
   import flash.display.DisplayObjectContainer;
   import flash.display.GradientType;
   import flash.display.InteractiveObject;
   import flash.display.Sprite;
   import flash.events.Event;
   import flash.events.MouseEvent;
   import flash.utils.getTimer;
   import survarium.data.ItemData;
   import flash.external.ExternalInterface;
   import flash.geom.Matrix;
   import survarium.controls.InventoryList;
   import survarium.controls.Message;
   import survarium.data.LocalizationData;
   import survarium.upgrade.UpgradeWindow;

   // The actual lobby list and workshop over the match. The desk owns their temporary layout,
   // the hovered gun and the saved list position while choosing attachments.
   public class DeskMode
   {
      private static var _on:DeskMode;
      private var root:DisplayObjectContainer;
      private var hidden:Array = [];
      private var focus:InteractiveObject;
      private var dim:Sprite = new Sprite();
      private var list:InventoryList;
      private var restore:Function;
      private var workshop:UpgradeWindow;
      private var hand:uint;
      private var start:Object;
      private var shown:ItemData;
      private var hover:ItemData;
      private var since:int;
      private var weaponsSearch:String;
      private var weaponsScroll:Number;

      public static function get on() : Boolean
      {
         return _on != null;
      }

      // During teardown the hidden list draws the lobby's original rows while the
      // account guard is still up. Those rows must show their usual shop information.
      public static function get listing() : Boolean { return on && _on.list != null && _on.list.visible; }

      public static function get listX() : Number { return _on.list.x; }
      public static function get listY() : Number { return _on.list.y; }
      public static function get fitting() : Boolean { return on && _on.workshop != null && _on.workshop.sandbox != null; }

      public static function begin(root:DisplayObjectContainer, inventory:InventoryList, workshop:UpgradeWindow,
                                   gun:uint, start:Object) : void
      {
         if(on) return;
         _on = new DeskMode();
         _on.show(root,inventory,workshop,gun,start);
      }

      private function show(root:DisplayObjectContainer, inventory:InventoryList, workshop:UpgradeWindow,
                            gun:uint, start:Object) : void
      {
         this.root = root;
         this.list = inventory;
         this.workshop = workshop;
         this.hand = gun;
         this.start = start;
         focus = root.stage.focus;
         root.stage.focus = root;
         for(var i:int = 0; i < root.numChildren; i++)
         {
            var child:DisplayObject = root.getChildAt(i);
            if(child.visible)
            {
               hidden.push(child);
               child.visible = false;
            }
         }
         restore = list.showDesk();
         var width:Number = MainScene.stageWidth;
         var height:Number = MainScene.stageHeight;
         // Leave the model bright. Reserve the workshop column even while browsing, so choosing
         // a weapon does not jump the model sideways. Send the view centre in thousandths.
         var middle:Number = Math.max(1,(list.x - 212) / 2);
         var centre:uint = uint(Math.round(1000 * middle / width));
         var light:Matrix = new Matrix();
         light.createGradientBox(middle * 2.4,height,0,-middle * 0.2,-height * 0.06);
         dim.graphics.beginGradientFill(GradientType.RADIAL,[0x03080C,0x03080C,0x03080C],[0.06,0.17,0.78],[0,132,255],light);
         dim.graphics.drawRect(-4096,-4096,12288,12288);
         dim.graphics.endFill();
         dim.addEventListener(MouseEvent.MOUSE_DOWN,focusPreview);
         root.addChildAt(dim,0);
         ExternalInterface.call("srp_desk_view",centre);
         var kit:Array = gun == 0 ? list.kitWeaponDicts() : [gun];
         var rows:Object = list.itemsTileList.dataProvider;
         for(var index:int = 0; index < rows.length; index++)
         {
            if(kit.length && rows[index].dictId == kit[0])
            {
               list.itemsTileList.forceScrollToSelected(index);
               break;
            }
         }
         if(rows.length) look(rows[index < rows.length ? index : 0]);
      }

      // Hovering briefly on the way across the list must not request every model.
      public static function point(item:ItemData) : void
      {
         if(!on) return;
         _on.root.removeEventListener(Event.ENTER_FRAME,_on.hovered);
         _on.hover = item;
         if(!fitting && item != null && item != _on.shown && RangeEntry.offered(item))
         {
            _on.since = getTimer();
            _on.root.addEventListener(Event.ENTER_FRAME,_on.hovered);
         }
      }

      private function hovered(e:Event) : void
      {
         if(getTimer() - since < 140) return;
         look(hover);
         point(null);
      }

      private function look(item:ItemData) : void
      {
         shown = item;
         preview(workshop.sandboxFor(item,item.dictId == hand ? start : null));
      }

      public static function choose(item:ItemData) : void
      {
         if(!on || item == null) return;
         point(null);
         _on.root.stage.focus = _on.root;
         if(fitting)
         {
            UpgradeWindow.sandboxTakes(item);
            return;
         }
         if(!RangeEntry.offered(item)) return;
         _on.shown = item;
         _on.weaponsSearch = _on.list.deskSearch;
         _on.weaponsScroll = _on.list.scrollBar.position;
         var window:UpgradeWindow = _on.workshop;
         window.visible = true;
         _on.root.addChild(window);
         window.addEventListener(Event.CLOSE,_on.closed);
         window.openSandbox(item,item.dictId == _on.hand ? _on.start : null);
         filter();
      }

      private function hideWorkshop() : void
      {
         workshop.removeEventListener(Event.CLOSE,closed);
         workshop.visible = false;
         if(workshop.parent == root) root.removeChild(workshop);
      }

      private function closed(e:Event) : void
      {
         hideWorkshop();
         list.deskSearch = weaponsSearch;
         list.scrollBar.position = weaponsScroll;
         look(shown);
      }

      // The lobby camera handles the drag and wheel. The movie only identifies
      // its empty background for the lobby's existing get_mouse_over hit test.
      public static function background(target:*) : Boolean
      {
         return on && target === _on.dim;
      }

      private function focusPreview(e:MouseEvent) : void
      {
         root.stage.focus = root;
      }

      public static function back() : void
      {
         if(fitting) _on.workshop.closePopup();
      }

      public static function filter() : void
      {
         if(fitting) _on.list.deskSearch = "";
      }

      // Restore exactly what the lobby showed before Use. The guard stays up through teardown.
      public static function end(tell:Boolean) : void
      {
         var mode:DeskMode = _on;
         if(mode == null) return;
         mode.dim.removeEventListener(MouseEvent.MOUSE_DOWN,mode.focusPreview);
         point(null);
         if(fitting)
         {
            mode.workshop.removeEventListener(Event.CLOSE,mode.closed);
            mode.workshop.closePopup();
            mode.hideWorkshop();
         }
         mode.restore();
         mode.root.removeChild(mode.dim);
         for each(var child:DisplayObject in mode.hidden)
         {
            child.visible = true;
         }
         mode.root.stage.focus = mode.focus != null && mode.focus.stage != null ? mode.focus : null;
         _on = null;
         if(tell) ExternalInterface.call("srp_desk_close");
      }

      public static function preview(sandbox:RangeSandbox) : void
      {
         if(!on || sandbox == null || sandbox.round == 0) return;
         ExternalInterface.call.apply(null,["srp_desk_preview"].concat(sandbox.deskBuild()));
      }

      public static function pick(sandbox:RangeSandbox) : Boolean
      {
         if(!on || sandbox == null || sandbox.round == 0) return false;
         ExternalInterface.call.apply(null,["srp_desk_pick"].concat(sandbox.deskBuild()));
         return true;
      }

      public static function refused() : void
      {
         if(on) Message.showMessage("ok",LocalizationData.getName("st_srp_desk_refused"));
      }
   }
}
