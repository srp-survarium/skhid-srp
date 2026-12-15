package survarium.item
{
   import survarium.Util;
   import survarium.constants.ModifierType;
   import survarium.constants.PropertyDirection;
   import survarium.constants.QuickSlotSize;
   import survarium.data.ItemData;
   import survarium.data.BonusOrder;
   import survarium.data.ItemRolls;
   import survarium.data.RollKinds;
   import survarium.data.RollRows;
   import survarium.data.PropertiesDescriptor;
   import survarium.data.LocalizationData;

   // A bonus at the best value its modifications roll shows gold, not green; the reroll window shows
   // a bonus's range on hover (docs/notes/max-bonus.md) and what the item can roll
   // (docs/notes/possible-bonuses.md).
   public class ModificationRolls
   {

      // By prop_id, the values each kind of modification that shows the property rolls, [[values]] in
      // the order of the kinds, each weakest first as the cards print them: RollKinds, made by the
      // build of the game data the movie ships with by the server's rule (srp-lobby-tables, movie.json
      // `derived`): every kind of an item's mask that a roll gives. Made on first use; empty in a
      // build given no tables (a check), where nothing but a booster's bonus is gold.
      private static var byProperty:Object;

      private static function kindsShowing(propId:uint) : Array
      {
         var kinds:Array;
         var kind:String;
         if(!byProperty)
         {
            byProperty = {};
            kinds = [];
            for(kind in RollKinds.prop)
            {
               kinds.push(int(kind));
            }
            kinds.sort(Array.NUMERIC);
            for each(kind in kinds)
            {
               if(!byProperty[RollKinds.prop[kind]])
               {
                  byProperty[RollKinds.prop[kind]] = [];
               }
               byProperty[RollKinds.prop[kind]].push(valuesOf(kind));
            }
         }
         return byProperty[String(propId)] ? byProperty[String(propId)] : [];
      }

      // A kind's values (RollKinds), weakest first.
      private static function valuesOf(kind:String) : Array
      {
         var values:Array = [];
         var text:String;
         for each(text in String(RollKinds.values[kind]).split(" "))
         {
            values.push(Number(text));
         }
         return values;
      }

      // The values a bonus of `propId` at `value` rolls among, weakest first: those of the kind
      // showing the property that has the value, else the first kind's (the movie gets no
      // modification id, only {prop_id, prop_value}; the kinds that share a property, as weight or
      // reload on gear and on weapons, roll the same values); null for a property no kind rolls.
      private static function rollsOf(propId:uint, value:Number) : Array
      {
         var kinds:Array = kindsShowing(propId);
         var values:Array;
         var i:int;
         for each(values in kinds)
         {
            for(i = 0; i < values.length; i++)
            {
               if(Math.abs(values[i] - value) < EPSILON)
               {
                  return values;
               }
            }
         }
         return kinds.length ? kinds[0] : null;
      }

      private static const EPSILON:Number = 0.000001;

      public function ModificationRolls()
      {
         super();
      }

      // A {prop_id, prop_value} entry's value, read as the cards read it.
      public static function value(prop:Object) : Number
      {
         var number:Number = Number(prop.prop_value);
         if(isNaN(number))
         {
            number = Util.stringToNumber(String(prop.prop_value));
         }
         return number;
      }

      // Whether the value of a bonus reaches the best its property rolls, or, for a property that
      // does not roll, the most any modification gives it (isMost). What a piece holds (HOLDING) is
      // gold only at the value that rolls: ammo bags roll one value, +1, so a +1 line is gold,
      // rolled or built-in, and a built-in +2 is the piece's own size, green (owner 2026-12-06).
      public static function isBest(propId:uint, value:Number) : Boolean
      {
         var rolls:Array = rollsOf(propId,value);
         if(holds(propId))
         {
            return rolls != null && Math.abs(value - rolls[rolls.length - 1]) < EPSILON;
         }
         if(!rolls)
         {
            return isMost(propId,value);
         }
         return reaches(value,rolls[rolls.length - 1]);
      }

      // What a piece holds (ammo bags, item slots, pocket capacity, the artefact container): a size,
      // not a strength.
      private static const HOLDING:Array = [20,10,117,9];

      private static function holds(propId:uint) : Boolean
      {
         var held:uint;
         for each(held in HOLDING)
         {
            if(held == propId)
            {
               return true;
            }
         }
         return false;
      }

      // Whether a bonus of a property that does not roll is the most any modification of the game
      // gives that property (RollRows: every modification, built-in ones too), "the highest level
      // achievable" (owner 2026-10-22): the golden weapons' silver, the premium armour's
      // experience and reputation, the Freedom suit's energy costs -100 % (owner 2026-12-06), the
      // sight sway -20 %.
      private static function isMost(propId:uint, value:Number) : Boolean
      {
         var known:Boolean = false;
         var row:Object;
         var given:Number;
         for each(row in RollRows.rows)
         {
            given = Number(row.value);
            if(uint(row.prop) != propId || given * value <= 0)
            {
               continue;
            }
            if(Math.abs(given) > Math.abs(value) + EPSILON)
            {
               return false;
            }
            known = true;
         }
         return known;
      }

      private static function reaches(value:Number, best:Number) : Boolean
      {
         return value * best > 0 && Math.abs(value) >= Math.abs(best) - EPSILON;
      }

      // The style of a bonus line's value: red for a loss, gold at the best roll, green below it.
      public static function style(description:Object, propId:uint, value:Number) : String
      {
         return styleOf(description,value,isBest(propId,value));
      }

      // The style of a bonus line on an item's card (its modifications' lines and their sums, which
      // Alt keeps): a booster's bonus is gold, any other by its value (style). A booster's bonuses
      // are all built-in (its config's default_modifications: no roll, no defect, nothing to
      // better), so each is the most it gives (the owner, 2026-11-06), whether its property rolls
      // on other items (the regeneration +15 %) or not (the artefact cooldown -20 %).
      public static function styleOn(item:ItemData, description:Object, propId:uint, value:Number) : String
      {
         return styleOf(description,value,isBooster(item) || isBest(propId,value));
      }

      // A booster fills a whole pocket (fills_whole_pocket), as no other item does.
      private static function isBooster(item:ItemData) : Boolean
      {
         return item.quickSlotItemSize == QuickSlotSize.WHOLE;
      }

      // The style of a line that rolls nothing (a set's bonus): green a gain, red a loss.
      public static function plainStyle(description:Object, value:Number) : String
      {
         return styleOf(description,value,false);
      }

      private static function styleOf(description:Object, value:Number, best:Boolean) : String
      {
         var good:Boolean = description.direction == PropertyDirection.LOWER_IS_BETTER && value < 0 || description.direction == PropertyDirection.HIGHER_IS_BETTER && value > 0;
         if(!good)
         {
            return "red";
         }
         return best ? "gold" : "green";
      }

      // A value as the cards show it: "+5%", or "+8" with the property's postfix.
      public static function format(description:Object, value:Number) : String
      {
         return signed(description,value) + postfixOf(description);
      }

      private static function signed(description:Object, value:Number) : String
      {
         var add:Boolean = description.modifier_type == ModifierType.ADD;
         return (value >= 0 ? "+" : "") + Util.fixed(add ? value : value * 100,2);
      }

      private static function postfixOf(description:Object) : String
      {
         var postfix:String = description.modifier_type == ModifierType.ADD ? description.postfix : "%";
         return postfix ? postfix : "";
      }

      // The kinds of modification an item can roll, [{kind, prop_id, icon, values, group}] (values:
      // what it rolls as the cards print them, the weakest first; group: its property's BonusGroup),
      // a group at a time, in the cards' order of properties within one (BonusOrder; a property it
      // lacks after them all, by kind, a group of its own); [] for an item that rolls nothing
      // (docs/notes/possible-bonuses.md). ItemRolls and RollKinds are made by the build of the game
      // data the movie ships with, by the server's rule (srp-lobby-tables, movie.json `derived`):
      // nothing here is kept by hand.
      public static function kindsOf(dictId:uint) : Array
      {
         var cell:String = ItemRolls.kinds[String(dictId)];
         var rows:Object = {};
         var kinds:Array = [];
         var i:int;
         var kind:String;
         var row:Object;
         for(i = 0; i < BonusOrder.lines.length; i++)
         {
            rows[BonusOrder.lines[i].prop] = {rank:i,group:BonusOrder.lines[i].group};
         }
         for each(kind in cell ? cell.split(" ") : [])
         {
            row = rows[uint(RollKinds.prop[kind])];
            kinds.push({
               kind:int(kind),
               prop_id:uint(RollKinds.prop[kind]),
               icon:uint(RollKinds.icon[kind]),
               values:valuesOf(kind),
               group:(row ? int(row.group) : int.MAX_VALUE),
               rank:(row ? int(row.rank) : BonusOrder.lines.length)
            });
         }
         kinds.sortOn(["group","rank","kind"],Array.NUMERIC);
         return kinds;
      }

      // A kind's values on one line, weakest first: "+3 +4 +5%", each in its card colour (the
      // best, the last, gold), `rolled` (NaN for none) white in brackets as rangeTip marks it.
      public static function steps(description:Object, values:Array, rolled:Number) : String
      {
         var parts:Array = [];
         var marked:Boolean = false;
         var text:String;
         for(var i:int = 0; i < values.length; i++)
         {
            text = signed(description,values[i]) + (i == values.length - 1 ? postfixOf(description) : "");
            if(!marked && Math.abs(values[i] - rolled) < EPSILON)
            {
               marked = true;
               parts.push(Util.styledChar("[" + text + "]","white"));
            }
            else
            {
               parts.push(Util.styledChar(text,styleOf(description,values[i],i == values.length - 1)));
            }
         }
         return parts.join(" ");
      }

      // A bonus line of the reroll or craft window (ModificatorListRenderer) shows the values its
      // modification rolls on hover, the rolled one marked (rangeTip; the renderer's tip shows
      // `name`).
      public static function withRange(option:Object, modifier:Object) : Object
      {
         var tip:String = rangeTip(modifier);
         if(tip)
         {
            option.name = tip;
         }
         return option;
      }

      // What a bonus line of `props` ({prop_id, prop_value} entries) does in play, one line: each
      // property's BonusOrder `tip`, a dictionary text (docs/notes/built-in-bonuses.md, "What a line
      // does"). An item card's line shows it on hover (ModificatorListRenderer's tip shows `name`);
      // null for none.
      public static function explain(props:Array) : String
      {
         var texts:Array = [];
         for each(var prop:Object in props)
         {
            for each(var row:Object in BonusOrder.lines)
            {
               if(row.prop == int(prop.prop_id))
               {
                  var text:String = LocalizationData.getName(row.tip);
                  if(texts.indexOf(text) < 0) texts.push(text);
                  break;
               }
            }
         }
         return texts.length > 0 ? texts.join("; ") : null;
      }
      
      // A modification's range, one line: "Damage: +3%  [+4%]  +5%". The others grey,
      // the rolled one white in brackets (plain ASCII: the lobby's font lacks symbols); no gold
      // here (owner 2026-10-22: it confused). "" for one that does not roll.
      public static function rangeTip(modifier:Object) : String
      {
         var descriptor:PropertiesDescriptor = PropertiesDescriptor.getPropertiesDescriptor("properties");
         if(!modifier || !modifier.props || !descriptor)
         {
            return "";
         }
         var tip:String = "";
         var prop:Object;
         var rolls:Array;
         var description:Object;
         var rolled:Number;
         var parts:Array;
         var marked:Boolean;
         var i:uint;
         var text:String;
         for each(prop in modifier.props)
         {
            rolled = value(prop);
            rolls = rollsOf(uint(prop.prop_id),rolled);
            if(!rolls)
            {
               continue;
            }
            description = descriptor.getPropertyDescription(prop.prop_id);
            if(!description || description.prop_name == undefined)
            {
               continue;
            }
            parts = [];
            marked = false;
            i = 0;
            while(i < rolls.length)
            {
               text = format(description,rolls[i]);
               if(!marked && Math.abs(rolls[i] - rolled) < EPSILON)
               {
                  marked = true;
                  parts.push(Util.styledChar("[" + text + "]","white"));
               }
               else
               {
                  parts.push(Util.styledChar(text,"gray"));
               }
               i++;
            }
            tip += (tip ? "   " : "") + description.prop_name + ": " + parts.join("  ");
         }
         return tip;
      }
   }
}
