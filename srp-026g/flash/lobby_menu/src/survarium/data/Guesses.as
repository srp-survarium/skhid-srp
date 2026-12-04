package survarium.data
{
   import survarium.constants.ItemPlace;

   // The lobby's actions shown at once (docs/notes/lobby-prediction.md): what the server last gave
   // the movie (the shown kit, the inventory, the silver), what the guesses are made on, and the
   // guesses, oldest first. No display: LocalPlayerProfile draws what `shown` gives.
   //
   // A guess is made on the server's state at the last answer (or its latest while no guess waits
   // for an answer), never on a state pushed between: the server pushes what a request did before
   // the answer to its mark, so a push that comes while guesses wait may hold some of them already,
   // and a buy or a sale made again on it would be shown twice.
   //
   // A guess is one of:
   // - MOVES {moves}: a relocate list of items that are no stack, shown on the kit;
   // - SEND {moves}: a relocate list shown nothing (a bought stack's), held only for its ids;
   // - BUY {dictId, steps, units, cost, seller, slot, kit, ids}: `ids` the guessed ids of the
   //   items it makes (one for a stack); `slot` ItemPlace.INVENTORY or the kit slot the first goes
   //   into;
   // - SELL {id, steps, units, pay}: `units` the stack's units it takes (0: not a stack).
   // A guess whose request names a guessed id is held: not sent until its buy's answer names the
   // item, then sent with the server's id.
   public class Guesses
   {
      public static const MOVES:int = 1;

      public static const SEND:int = 2;

      public static const BUY:int = 3;

      public static const SELL:int = 4;

      public static const REROLL:int = 5;

      // The parts a change is drawn in (a bit set).
      public static const KIT:int = 1;

      public static const INVENTORY:int = 2;

      public static const MONEY:int = 4;

      public static const ALL:int = KIT | INVENTORY | MONEY;

      // The ids the movie gives the items it bought by guess, until the server names them: far
      // above any the server gives (an account's items count up from 1), and an int (the movie
      // keeps item ids as ints too).
      public static const FIRST_GUESSED_ID:uint = 0x70000000;

      // An item that is no stack as the exe hands a new one over: condition 100 (0x287FE7 shows
      // round(v * 0.0001) of the server's 1 000 000).
      public static const NEW_CONDITION:uint = 100;

      private static var _nextId:uint = FIRST_GUESSED_ID;

      // The server's last kit, inventory and silver (null: none yet).
      private var _latest:Object = {kit:null,inventory:null,money:null};

      // What the guesses are made on.
      private var _base:Object = {kit:null,inventory:null,money:null};

      // Every guess shown, oldest first.
      private var _made:Array = [];

      // The guesses whose request and mark went out, in the order sent: the answers come in it.
      private var _asked:Array = [];

      public function Guesses()
      {
         super();
      }

      public static function guessedId(id:uint) : Boolean
      {
         return id >= FIRST_GUESSED_ID;
      }

      // A new guessed id.
      public static function newId() : uint
      {
         return _nextId++;
      }

      // The server's kit, inventory or silver (`part`): the parts to draw again.
      public function server(part:int, value:*) : int
      {
         this._latest[field(part)] = value;
         if(this._asked.length > 0)
         {
            return 0;
         }
         this._base[field(part)] = value;
         return part;
      }

      // update_inventory_item: one item of the server's inventory again, its fields over the old.
      public function serverItem(value:Object) : void
      {
         this._latest.inventory = merged(this._latest.inventory,value);
         this._base.inventory = merged(this._base.inventory,value);
      }

      public function latest(part:int) : *
      {
         return this._latest[field(part)];
      }

      public function get waiting() : int
      {
         return this._asked.length;
      }

      public function get made() : int
      {
         return this._made.length;
      }

      // A guess made: held when its request names an item still unnamed, else asked (its request
      // and mark go out now). True when it is held.
      public function guess(made:Object) : Boolean
      {
         this._made.push(made);
         if(names(made).some(function(id:uint, i:int, a:Array):Boolean
         {
            return guessedId(id);
         }))
         {
            return true;
         }
         this._asked.push(made);
         return false;
      }

      // The parts a guess is drawn in.
      public static function parts(made:Object) : int
      {
         switch(made.kind)
         {
            case MOVES:
               return KIT;
            case BUY:
               return INVENTORY | MONEY | (made.slot == ItemPlace.INVENTORY ? 0 : KIT);
            case REROLL:
               return made.donor ? MONEY | INVENTORY | KIT : MONEY;
            case SELL:
               return INVENTORY | MONEY | (made.units == 0 ? KIT : 0);
            default:
               return 0;
         }
      }

      // The answer to the oldest mark (`K1;1`): its guess goes and the server's latest state is
      // the base. A buy's answer names its items: the held guesses on them are sent (`released`,
      // in the order made, already asked) or, for a buy refused, dropped. `K1;0` (any other): every
      // guess goes. {redraw: the parts to draw, adopted: those of them whose server's state is new,
      // released: [guesses]}.
      public function answer(answer:int) : Object
      {
         var redraw:int = 0;
         var adopted:int = 0;
         var released:Array = [];
         if(answer != 1)
         {
            for each(var dropped:Object in this._made)
            {
               redraw |= parts(dropped);
            }
            this._made.length = 0;
            this._asked.length = 0;
            adopted = this.adopt();
            return {redraw:redraw | adopted,adopted:adopted,released:released};
         }
         var answered:Object = this._asked.shift();
         if(answered == null)
         {
            return {redraw:0,adopted:0,released:released};
         }
         this._made.splice(this._made.indexOf(answered),1);
         var before:Array = this._base.inventory;
         adopted = this.adopt();
         redraw = parts(answered) | adopted;
         if(answered.kind == BUY)
         {
            redraw |= this.nameBought(answered,before == null ? [] : before,this._base.inventory == null ? [] : this._base.inventory,released);
         }
         return {redraw:redraw,adopted:adopted,released:released,rollItem:answered.rollItem};
      }

      // The base is the server's latest: the parts whose state changed.
      private function adopt() : int
      {
         var changed:int = 0;
         for each(var part:int in [KIT,INVENTORY,MONEY])
         {
            if(this._base[field(part)] !== this._latest[field(part)])
            {
               this._base[field(part)] = this._latest[field(part)];
               changed |= part;
            }
         }
         return changed;
      }

      // The ids `bought` guessed, named from what the server's inventory has at its answer and had
      // not before (a stack: the stack of its dict id, new or not); every held guess rewritten
      // with them, and sent once it names no unnamed item, or dropped when its buy made none.
      private function nameBought(bought:Object, before:Array, after:Array, released:Array) : int
      {
         var known:Object = {};
         for each(var old:Object in before)
         {
            known[uint(old.id)] = true;
         }
         var found:Array = [];
         for each(var entry:Object in after)
         {
            if(uint(entry.dictId) == uint(bought.dictId) && (bought.units > 0 || !known[uint(entry.id)]))
            {
               found.push(uint(entry.id));
            }
         }
         found.sort(Array.NUMERIC);
         var named:Object = {};
         var refused:Object = {};
         for(var i:int = 0; i < bought.ids.length; i++)
         {
            if(i < found.length)
            {
               named[bought.ids[i]] = found[i];
            }
            else
            {
               refused[bought.ids[i]] = true;
            }
         }
         var redraw:int = 0;
         for(var at:int = 0; at < this._made.length; )
         {
            var made:Object = this._made[at];
            if(this._asked.indexOf(made) != -1)
            {
               at++;
               continue;
            }
            if(names(made).some(function(id:uint, n:int, a:Array):Boolean
            {
               return refused[id] == true;
            }))
            {
               this._made.splice(at,1);
               redraw |= parts(made);
               continue;
            }
            rename(made,named);
            if(!names(made).some(function(id:uint, n:int, a:Array):Boolean
            {
               return guessedId(id);
            }))
            {
               this._asked.push(made);
               released.push(made);
            }
            at++;
         }
         return redraw;
      }

      // The item ids a guess's request names.
      private static function names(made:Object) : Array
      {
         var ids:Array = [];
         if(made.kind == MOVES || made.kind == SEND)
         {
            for each(var move:Object in made.moves)
            {
               ids.push(uint(move.id));
            }
         }
         else if(made.kind == SELL)
         {
            ids.push(uint(made.id));
         }
         return ids;
      }

      private static function rename(made:Object, named:Object) : void
      {
         if(made.kind == MOVES || made.kind == SEND)
         {
            for each(var move:Object in made.moves)
            {
               if(named[uint(move.id)] != undefined)
               {
                  move.id = named[uint(move.id)];
               }
            }
         }
         else if(made.kind == SELL && named[uint(made.id)] != undefined)
         {
            made.id = named[uint(made.id)];
         }
      }

      // `part` as the base with every guess made again on it, in order (null: the server gave none).
      public function shown(part:int) : *
      {
         var value:* = this._base[field(part)];
         if(value == null)
         {
            return value;
         }
         for each(var made:Object in this._made)
         {
            value = apply(part,value,made);
         }
         return value;
      }

      private static function apply(part:int, value:*, made:Object) : *
      {
         if(part == KIT)
         {
            return kitAfter(value,made);
         }
         if(part == INVENTORY)
         {
            return inventoryAfter(value as Array,made);
         }
         return moneyAfter(uint(value),made);
      }

      private static function kitAfter(kit:Object, made:Object) : Object
      {
         var moves:Array;
         if(made.kind == MOVES)
         {
            moves = made.moves;
         }
         else if(made.kind == BUY && made.slot != ItemPlace.INVENTORY)
         {
            moves = [Relocation.move(made.kit,made.ids[0],made.dictId,ItemPlace.INVENTORY,made.slot,1)];
         }
         else if(made.kind == REROLL && made.donor)
         {
            moves = [Relocation.move(kit.profileId,made.donor,0,ItemPlace.INVENTORY,ItemPlace.INVENTORY,1)];
         }
         else if(made.kind == SELL && made.units == 0)
         {
            moves = [Relocation.move(kit.profileId,made.id,0,ItemPlace.INVENTORY,ItemPlace.INVENTORY,1)];
         }
         for each(var move:Object in moves)
         {
            var placed:Object = Relocation.placed(kit,move);
            if(placed != null)
            {
               kit = placed;
            }
         }
         return kit;
      }

      private static function inventoryAfter(items:Array, made:Object) : Array
      {
         var after:Array;
         var entry:Object;
         var at:int;
         if(made.kind == BUY)
         {
            after = items.concat();
            if(made.units > 0)
            {
               at = indexOf(after,"dictId",uint(made.dictId));
               if(at != -1)
               {
                  after[at] = withCount(after[at],uint(after[at].condition_or_stack) + uint(made.units));
                  return after;
               }
               after.push(newEntry(made.ids[0],made.dictId,made.seller,made.units));
               return after;
            }
            for each(var id:uint in made.ids)
            {
               after.push(newEntry(id,made.dictId,made.seller,NEW_CONDITION));
            }
            return after;
         }
         if(made.kind == REROLL && made.donor)
         {
            after = items.concat();
            at = indexOf(after,"id",made.donor);
            if(at >= 0) after.splice(at,1);
            at = indexOf(after,"id",made.rollItem);
            if(at >= 0)
            {
               entry = withCount(after[at],after[at].condition_or_stack);
               entry.modifiers = entry.modifiers ? entry.modifiers.concat([made.modifier]) : [made.modifier];
               entry.rarity_level = uint(entry.rarity_level) + 1;
               after[at] = entry;
            }
            return after;
         }
         if(made.kind == SELL)
         {
            at = indexOf(items,"id",uint(made.id));
            if(at == -1)
            {
               return items;
            }
            after = items.concat();
            entry = after[at];
            if(made.units > 0 && uint(entry.condition_or_stack) > uint(made.units))
            {
               after[at] = withCount(entry,uint(entry.condition_or_stack) - uint(made.units));
            }
            else
            {
               after.splice(at,1);
            }
            return after;
         }
         return items;
      }

      private static function moneyAfter(money:uint, made:Object) : uint
      {
         if(made.kind == BUY || made.kind == REROLL)
         {
            return money > uint(made.cost) ? money - uint(made.cost) : 0;
         }
         if(made.kind == SELL)
         {
            return money + uint(made.pay);
         }
         return money;
      }

      // An inventory entry as the exe hands the movie a new one (setup_inventory_data's fields).
      private static function newEntry(id:uint, dictId:uint, seller:uint, count:uint) : Object
      {
         return {
            id:id,
            dictId:dictId,
            faction_id:seller,
            condition_or_stack:count,
            repair_time:0,
            reroll_time:0,
            is_attached_to:0,
            upgrades:[],
            modifiers:[],
            rarity_level:0
         };
      }

      private static function withCount(entry:Object, count:uint) : Object
      {
         var copy:Object = {};
         for(var key:String in entry)
         {
            copy[key] = entry[key];
         }
         copy.condition_or_stack = count;
         return copy;
      }

      private static function merged(items:Array, value:Object) : Array
      {
         if(items == null)
         {
            return items;
         }
         var at:int = indexOf(items,"id",uint(value.id));
         if(at == -1)
         {
            return items;
         }
         var copy:Object = {};
         var key:String;
         for(key in items[at])
         {
            copy[key] = items[at][key];
         }
         for(key in value)
         {
            copy[key] = value[key];
         }
         var after:Array = items.concat();
         after[at] = copy;
         return after;
      }

      private static function indexOf(items:Array, field:String, value:uint) : int
      {
         for(var i:int = 0; i < items.length; i++)
         {
            if(uint(items[i][field]) == value)
            {
               return i;
            }
         }
         return -1;
      }

      private static function field(part:int) : String
      {
         return part == KIT ? "kit" : (part == INVENTORY ? "inventory" : "money");
      }
   }
}
