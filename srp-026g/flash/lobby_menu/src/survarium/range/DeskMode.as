package survarium.range
{
   import flash.display.DisplayObject;
   import flash.display.DisplayObjectContainer;
   import flash.display.Sprite;
   import flash.external.ExternalInterface;
   import survarium.controls.Message;
   import survarium.data.LocalizationData;

   // The shooting range's weapon desk (docs/notes/shooting-range-desk.md, 2.9): this movie shown by
   // the exe over a running range match, with only the inventory window (its weapons, the
   // inventory's and the shop's) and the workshop's sandbox on the stage, over a dim of the match.
   // Begun by the exe (LobbyMenu.srp_desk_open), ended by it (LobbyMenu.srp_desk_close: Esc, Use, a
   // pick the server took, the player's death, the match's end) or by the player closing the
   // inventory window, which tells the exe (`srp_desk_close`). The sandbox's Go asks the exe for the
   // build (`srp_desk_pick`); a refusal comes back as a message (LobbyMenu.srp_desk_refused).
   //
   // While it is on nothing may change the account: RangeSandbox.refuses refuses at every door the
   // sandbox's guard keeps, the inventory's menu offers only the weapon's sandbox ("Change weapon"),
   // the character panel and the item card are not shown, and the game's workbench is not asked
   // (srp_range_preview: there is no lobby scene in a match, the sandbox is the same in 2D).
   public class DeskMode
   {
      // The desk mode on now, null when none is.
      private static var _on:DeskMode = null;

      private var _root:DisplayObjectContainer;

      // The match under the windows, darkened; under every child of the root.
      private var _dim:Sprite;

      // The root's children it hid, shown again at its end.
      private var _hidden:Array = [];

      // Closes its windows as their own closes do (the root's), at its end.
      private var _closeWindows:Function;

      // Its end under way: the windows' closes do not end it again nor tell the exe.
      private var _ending:Boolean = false;

      public function DeskMode(root:DisplayObjectContainer, kept:Array, closeWindows:Function)
      {
         super();
         this._root = root;
         this._closeWindows = closeWindows;
         for(var i:int = 0; i < root.numChildren; i++)
         {
            var child:DisplayObject = root.getChildAt(i);
            if(child.visible && kept.indexOf(child) == -1)
            {
               child.visible = false;
               this._hidden.push(child);
            }
         }
         this._dim = new Sprite();
         this._dim.graphics.beginFill(0,0.6);
         this._dim.graphics.drawRect(-4096,-4096,12288,12288);
         this._dim.graphics.endFill();
         this._dim.mouseEnabled = false;
         root.addChildAt(this._dim,0);
      }

      public static function get on() : Boolean
      {
         return _on != null;
      }

      // Begins it on `root`: every child of it but `kept` hidden. Nothing when it is on already.
      public static function begin(root:DisplayObjectContainer, kept:Array, closeWindows:Function) : void
      {
         if(_on == null)
         {
            _on = new DeskMode(root,kept,closeWindows);
         }
      }

      // Its end, once: its windows closed (the guards still on while they close), the root's
      // children shown again, the dim gone; `tell`: the player ended it, the exe is told.
      public static function end(tell:Boolean) : void
      {
         var mode:DeskMode = _on;
         if(mode == null || mode._ending)
         {
            return;
         }
         mode._ending = true;
         mode._closeWindows();
         for each(var child:DisplayObject in mode._hidden)
         {
            child.visible = true;
         }
         if(mode._dim.parent != null)
         {
            mode._dim.parent.removeChild(mode._dim);
         }
         _on = null;
         if(tell)
         {
            ExternalInterface.call("srp_desk_close");
         }
      }

      // The sandbox's Go: its build asked of the exe (gun, scope, muzzle, grip, second sight, side,
      // parts mask, round), which closes the menus when the server takes it. False when it is off.
      public static function pick(sandbox:RangeSandbox) : Boolean
      {
         if(_on == null || _on._ending || sandbox == null)
         {
            return false;
         }
         ExternalInterface.call.apply(null,["srp_desk_pick"].concat(sandbox.deskBuild()));
         return true;
      }

      // The server refused the build asked for: said, the sandbox stays open.
      public static function refused() : void
      {
         if(_on != null)
         {
            Message.showMessage("ok",LocalizationData.getName("st_srp_desk_refused"));
         }
      }
   }
}
