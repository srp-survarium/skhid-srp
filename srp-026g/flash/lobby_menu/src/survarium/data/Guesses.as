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
   // - SELL {id, steps, units, pay}: `units` the stack's units it takes (0: not a stack);
   // - REROLL {cost, rollItem, donor, modifier};
   // - CALL {name, args, at}: an exe call that names items (`at`: the indexes of `args` that are
   //   item ids), shown nothing; kept here only while it is held.
   //
   // A guessed id never leaves the movie (lobby-prediction.md, "Guessed ids never sent"): every
   // request goes through `guess`, which puts the server's id in place of each guessed id named
   // already, holds a request that names one whose buy waits for its answer (sent at that answer
   // with the server's id) and drops one that names one no buy made.
   public class Guesses
   {
      public static const MOVES:int = 1;

      public static const SEND:int = 2;

      public static const BUY:int = 3;

      public static const SELL:int = 4;

      public static const REROLL:int = 5;

      public static const CALL:int = 6;

      // What `guess` does with a request: sent now (a guess is asked: its request and mark go
      // out), held until the buy of an item it names is answered, or dropped (never sent).
      public static const ASK:int = 0;

      public static const HOLD:int = 1;

      public static const DROP:int = 2;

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

      // A guessed id is waiting while its buy is (in `_made`), then named or gone for good: named
      // (here: the server's id of the item; a window opened on the item before its buy's answer
      // still names it by the guessed id) or gone (its buy refused, or dropped by a reset). An id
      // is in one of the two at most.
      private var _named:Object = {};

      private var _gone:Object = {};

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

      // Whether `value` (the exe's, as it hands the movie the server's state: plain objects,
      // arrays and numbers or strings) holds what `before` held: every field of `value` the same in
      // `before`, arrays of the same length. Fields the movie added to `before` while drawing it
      // (a modifier's textValue) are not compared.
      public static function same(value:*, before:*) : Boolean
      {
         // the very same value (most fields are plain numbers that did not change): no walk, and
         // below no call for it; a whole inventory is compared at every answer of the server's
         if(value === before)
         {
            return true;
         }
         var held:*;
         var was:*;
         if(value is Array)
         {
            var list:Array = before as Array;
            if(list == null || list.length != (value as Array).length)
            {
               return false;
            }
            for(var i:int = 0; i < list.length; i++)
            {
               held = value[i];
               was = list[i];
               if(held !== was && !same(held,was))
               {
                  return false;
               }
            }
            return true;
         }
         if(value != null && typeof value == "object")
         {
            if(before == null || typeof before != "object")
            {
               return false;
            }
            for(var key:String in value)
            {
               held = value[key];
               was = before[key];
               if(held !== was && !same(held,was))
               {
                  return false;
               }
            }
            return true;
         }
         // the exe's numbers are its floats: a value the movie worked out (a guessed modifier's) is
         // the same within a float's precision
         if(typeof value == "number" && typeof before == "number")
         {
            return value == before || Math.abs(value - before) <= 0.000001 * Math.max(1,Math.abs(value));
         }
         return value === before;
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

      // update_inventory_item: one item of the server's inventory again, its fields over the old (an
      // item the inventory lacks: added).
      public function serverItem(value:Object) : void
      {
         // one array when the base is the latest (no guess waits for an answer): the next answer
         // finds the inventory unchanged, as the item is drawn already
         var same:Boolean = this._base.inventory === this._latest.inventory;
         this._latest.inventory = merged(this._latest.inventory,value);
         this._base.inventory = same ? this._latest.inventory : merged(this._base.inventory,value);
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

      // A request made (a guess, or a CALL): the server's id put in place of every guessed id
      // named already, then DROP when it names a gone one, HOLD (kept, sent at its buy's answer)
      // when it names one still waiting, else ASK: a guess is asked (its request and mark go out
      // now), a CALL goes out now and is not kept.
      public function guess(made:Object) : int
      {
         rename(made,this._named);
         var gone:Object = this._gone;
         var ids:Array = names(made);
         if(ids.some(function(id:uint, i:int, a:Array):Boolean
         {
            return gone[id] == true;
         }))
         {
            return DROP;
         }
         if(ids.some(function(id:uint, i:int, a:Array):Boolean
         {
            return guessedId(id);
         }))
         {
            this._made.push(made);
            return HOLD;
         }
         if(made.kind != CALL)
         {
            this._made.push(made);
            this._asked.push(made);
         }
         return ASK;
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
      // in the order made, already asked, a CALL no longer kept) or, for a buy refused, dropped
      // (`dropped`). `K1;0` (any other): every guess goes (the held ones in `dropped`), and the
      // guessed ids of the buys waiting are gone. {redraw: the parts to draw, adopted: those of
      // them whose server's state is new, released: [guesses], dropped: [guesses held and dropped]}.
      public function answer(answer:int) : Object
      {
         var redraw:int = 0;
         var adopted:int = 0;
         var released:Array = [];
         var dropped:Array = [];
         if(answer != 1)
         {
            for each(var made:Object in this._made)
            {
               redraw |= parts(made);
               if(made.kind == BUY)
               {
                  for each(var id:uint in made.ids)
                  {
                     this._gone[id] = true;
                  }
               }
               else if(this._asked.indexOf(made) == -1)
               {
                  dropped.push(made);
               }
            }
            this._made.length = 0;
            this._asked.length = 0;
            adopted = this.adopt();
            return {redraw:redraw | adopted,adopted:adopted,released:released,dropped:dropped};
         }
         var answered:Object = this._asked.shift();
         if(answered == null)
         {
            return {redraw:0,adopted:0,released:released,dropped:dropped};
         }
         this._made.splice(this._made.indexOf(answered),1);
         var before:Array = this._base.inventory;
         adopted = this.adopt();
         redraw = parts(answered) | adopted;
         if(answered.kind == BUY)
         {
            redraw |= this.nameBought(answered,before == null ? [] : before,this._base.inventory == null ? [] : this._base.inventory,released,dropped);
         }
         return {redraw:redraw,adopted:adopted,released:released,dropped:dropped,rollItem:answered.rollItem};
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
      // with them, and sent once it names no unnamed item, or dropped when its buy made none. The
      // names are kept: a later request may still name an item by its guessed id.
      private function nameBought(bought:Object, before:Array, after:Array, released:Array, dropped:Array) : int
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
         var named:Object = this._named;
         var gone:Object = this._gone;
         for(var i:int = 0; i < bought.ids.length; i++)
         {
            if(i < found.length)
            {
               named[bought.ids[i]] = found[i];
            }
            else
            {
               gone[bought.ids[i]] = true;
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
               return gone[id] == true;
            }))
            {
               this._made.splice(at,1);
               redraw |= parts(made);
               dropped.push(made);
               continue;
            }
            rename(made,named);
            if(names(made).some(function(id:uint, n:int, a:Array):Boolean
            {
               return guessedId(id);
            }))
            {
               at++;
               continue;
            }
            released.push(made);
            if(made.kind == CALL)
            {
               this._made.splice(at,1);
               continue;
            }
            this._asked.push(made);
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
         else if(made.kind == REROLL)
         {
            ids.push(uint(made.rollItem),uint(made.donor));
         }
         else if(made.kind == CALL)
         {
            for each(var at:int in made.at)
            {
               ids.push(uint(made.args[at]));
            }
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
         else if(made.kind == REROLL)
         {
            if(named[uint(made.rollItem)] != undefined)
            {
               made.rollItem = named[uint(made.rollItem)];
            }
            if(named[uint(made.donor)] != undefined)
            {
               made.donor = named[uint(made.donor)];
            }
         }
         else if(made.kind == CALL)
         {
            for each(var at:int in made.at)
            {
               if(named[uint(made.args[at])] != undefined)
               {
                  made.args[at] = named[uint(made.args[at])];
               }
            }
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
            return items.concat([value]);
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
