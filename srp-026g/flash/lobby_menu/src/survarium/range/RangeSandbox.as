package survarium.range
{
   import flash.external.ExternalInterface;
   import survarium.constants.CosmeticSlot;
   import survarium.data.PartMods;

   // The shooting range's sandbox (docs/notes/shooting-range-menu.md, "The sandbox"): one weapon's
   // build tried in the workshop window for free (UpgradeWindow.openSandbox), owned or not. This is
   // its whole state: the weapon, the owned item it starts from (0 for a shop or locked weapon), what
   // each attachment slot holds (the scope, muzzle device, grip, second sight and the parts' slots,
   // as the window numbers them: CosmeticSlot, then 7 to 13), the second sight's side and the round.
   //
   // While one is open (`isOpen`) nothing may change the account: `refuses` is the one guard, asked
   // by every door of the account in the movie (LocalPlayerProfile's item calls, its moves and
   // sales, LobbyMenu.try_buy_item), and the sandbox's own paths never knock. The game is told the
   // build to show (`srp_range_preview`, docs/notes/client_patch.md 3.156) when it opens and after each change, and
   // `srp_range_preview_exit` when it closes; a game without that patch ignores both and the
   // sandbox works the same in 2D. Go hands `text()`, the long SR1 form of docs/notes/shooting-range.md, to
   // RangeLaunch.
   public class RangeSandbox
   {
      // The attachment slots it holds (the window's indexes).
      public static const SCOPE:int = CosmeticSlot.CAMOUFLAGE;

      public static const PART_FIRST:int = 7;

      public static const PART_LAST:int = 13;

      // The sandbox open now, null when none is.
      private static var _open:RangeSandbox = null;

      // The weapon's dict id, and the owned item it starts from (0: a shop or locked weapon).
      private var _weapon:int;

      private var _owned:uint;

      // Slot -> the item shown there (an inventory item or a shop entry: its dictId is what goes to
      // the range); slots holding nothing have no key.
      private var _held:Object;

      private var _side:int;

      // The rounds the weapon takes (dict ids, ascending) and the one chosen (0: none known).
      private var _rounds:Array;

      private var _round:int;

      // What Reset goes back to: the start's slots, side and round.
      private var _startHeld:Object;

      private var _startSide:int;

      private var _startRound:int;

      public function RangeSandbox(weapon:int, owned:uint, held:Object, side:int, rounds:Array, round:int)
      {
         super();
         this._weapon = weapon;
         this._owned = owned;
         this._rounds = rounds != null ? rounds.concat() : [];
         this._rounds.sort(Array.NUMERIC);
         if(this._rounds.indexOf(round) == -1)
         {
            round = this._rounds.length > 0 ? int(this._rounds[0]) : 0;
         }
         this._startHeld = copy(held);
         this._startSide = side;
         this._startRound = round;
         this.reset();
      }

      public static function get isOpen() : Boolean
      {
         return _open != null;
      }

      // A desk offer is free to try even before a weapon opens the workshop.
      // Keep the actual price and canBuy on the shared item for its return to the lobby.
      public static function get tryingItems() : Boolean
      {
         return isOpen || DeskMode.listing;
      }

      // The guard: while a sandbox is open, or the shooting range's desk is on (DeskMode), true (and
      // a trace) for every call that would change the account; its caller sends nothing then.
      public static function refuses(name:String, args:Array = null) : Boolean
      {
         if(_open == null && !DeskMode.on)
         {
            return false;
         }
         trace("range sandbox: refused",name,args);
         return true;
      }

      // The window opened it: the guard is on and the game shows the build.
      public function begin() : void
      {
         if(_open != null && _open != this)
         {
            _open.end();
         }
         _open = this;
         this.preview();
      }

      // The window closed (any way): the guard is off and the game shows its own again. Once.
      public function end() : void
      {
         if(_open != this)
         {
            return;
         }
         _open = null;
         if(DeskMode.on)
         {
            return;
         }
         try
         {
            ExternalInterface.call("srp_range_preview_exit");
         }
         catch(e:Error)
         {
         }
      }

      public function get weapon() : int
      {
         return this._weapon;
      }

      public function get owned() : uint
      {
         return this._owned;
      }

      // The item a slot holds, null for none.
      public function heldIn(slot:int) : Object
      {
         return this._held[slot] != undefined ? this._held[slot] : null;
      }

      // The dict id a slot holds, 0 for none.
      public function dictIn(slot:int) : int
      {
         var item:Object = this.heldIn(slot);
         return item != null ? int(item.dictId) : 0;
      }

      // The slots holding something, ascending.
      public function slots() : Array
      {
         var out:Array = [];
         for(var key:String in this._held)
         {
            out.push(int(key));
         }
         out.sort(Array.NUMERIC);
         return out;
      }

      // An item into a slot (null empties it); the game is shown the build. A second sight put in
      // the empty slot goes on the left, as the server puts it (SightPlace.LEFT); one in its place
      // keeps the side.
      public function put(slot:int, item:Object) : void
      {
         if(item == null)
         {
            delete this._held[slot];
         }
         else
         {
            if(slot == CosmeticSlot.SECOND_SIGHT && this.heldIn(slot) == null)
            {
               this._side = 0;
            }
            this._held[slot] = item;
         }
         this.preview();
      }

      public function get side() : int
      {
         return this._side;
      }

      public function set side(value:int) : void
      {
         this._side = value;
         this.preview();
      }

      public function get rounds() : Array
      {
         return this._rounds;
      }

      public function get round() : int
      {
         return this._round;
      }

      // The next (step 1) or the previous (-1) round the weapon takes, round the list.
      public function stepRound(step:int) : void
      {
         var count:int = this._rounds.length;
         if(count == 0)
         {
            return;
         }
         var at:int = this._rounds.indexOf(this._round);
         this._round = int(this._rounds[((at + step) % count + count) % count]);
         this.preview();
      }

      // Back to the start: the owned weapon's attachments as it wears them, a shop one's none.
      public function reset() : void
      {
         this._held = copy(this._startHeld);
         this._side = this._startSide;
         this._round = this._startRound;
         if(_open == this)
         {
            this.preview();
         }
      }

      // The long SR1 form (docs/notes/shooting-range.md): weapon, owned item, scope, muzzle device, grip, second
      // sight, its side, the round, the parts' dict ids (the slots' order) joined by commas.
      public function text() : String
      {
         var parts:Array = [];
         for(var slot:int = PART_FIRST; slot <= PART_LAST; slot++)
         {
            if(this.dictIn(slot) != 0)
            {
               parts.push(this.dictIn(slot));
            }
         }
         var second:int = this.dictIn(CosmeticSlot.SECOND_SIGHT);
         return "SR1;" + [this._weapon,this._owned,this.dictIn(SCOPE),this.dictIn(CosmeticSlot.MUZZLE),this.dictIn(CosmeticSlot.GRIP),second,second != 0 ? this._side : 0,this._round,parts.join(",")].join(";");
      }

      // The parts as the game's bench takes them (client_patch.md 3.156): bit i is the i-th of the weapon's
      // parts in their dict ids' order (its PartMods rows, as srp writes them).
      public function partsMask() : uint
      {
         var known:Array = partSet(this._weapon);
         var mask:uint = 0;
         for(var slot:int = PART_FIRST; slot <= PART_LAST; slot++)
         {
            var bit:int = known.indexOf(this.dictIn(slot));
            if(this.dictIn(slot) != 0 && bit >= 0 && bit < 32)
            {
               mask |= uint(1) << bit;
            }
         }
         return mask;
      }

      // The running range has its own scene and its own copy of this build.
      public function preview() : void
      {
         if(_open != this)
         {
            return;
         }
         if(DeskMode.on)
         {
            DeskMode.preview(this);
            return;
         }
         var second:int = this.dictIn(CosmeticSlot.SECOND_SIGHT);
         try
         {
            ExternalInterface.call("srp_range_preview",uint(this._weapon),uint(this.dictIn(SCOPE)),uint(this.dictIn(CosmeticSlot.MUZZLE)),uint(this.dictIn(CosmeticSlot.GRIP)),uint(second),uint(second != 0 ? this._side : 0),this.partsMask(),this._owned);
         }
         catch(e:Error)
         {
         }
      }

      // A weapon's parts by dict id, ascending (its PartMods rows): the mask's bit i is the i-th.
      public static function partSet(weapon:int) : Array
      {
         var known:Array = [];
         for each(var row:Object in PartMods.mods)
         {
            if(int(row.gun) == weapon && known.indexOf(int(row.part)) == -1)
            {
               known.push(int(row.part));
            }
         }
         known.sort(Array.NUMERIC);
         return known;
      }

      // The build as the desk asks for it (DeskMode.pick, srp_desk_pick): the weapon, the scope,
      // muzzle device, grip and second sight (0 none), the side (0 without a second sight), the
      // parts mask (partsMask) and the round.
      public function deskBuild() : Array
      {
         var second:int = this.dictIn(CosmeticSlot.SECOND_SIGHT);
         return [uint(this._weapon),uint(this.dictIn(SCOPE)),uint(this.dictIn(CosmeticSlot.MUZZLE)),uint(this.dictIn(CosmeticSlot.GRIP)),uint(second),uint(second != 0 ? this._side : 0),this.partsMask(),uint(this._round)];
      }

      private static function copy(held:Object) : Object
      {
         var out:Object = {};
         for(var key:String in held)
         {
            if(held[key] != null)
            {
               out[key] = held[key];
            }
         }
         return out;
      }
   }
}
