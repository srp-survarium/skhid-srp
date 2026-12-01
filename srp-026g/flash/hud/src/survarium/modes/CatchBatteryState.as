package survarium.modes
{
   // Catch the Battery (mode 19, docs/notes/catch-the-battery.md "The hud and the messages"): one
   // root.catch_battery_update, parsed once (parse: null for a call outside the contract's domains):
   // the viewed place's held seconds, the most of any place, the target, and the lying batteries
   // (pos_x = x, pos_y = -z, as the game's minimap objects).
   public class CatchBatteryState
   {
      // own, top, target, count, then two numbers a battery
      public static const HEAD:int = 4;

      // The most batteries a match plays (a config's victory_items_count, the rule's MAX_BATTERIES).
      public static const MOST_BATTERIES:int = 3;

      // The longest goal the rule takes, s (catch_battery_rule::Limits).
      public static const MOST_SECONDS:int = 3600;

      public var own:int;
      public var top:int;
      public var target:int;
      // {x, y}
      public var batteries:Array;

      public function CatchBatteryState()
      {
         super();
      }

      public static function parse(values:Array) : CatchBatteryState
      {
         var why:String = refusal(values);
         if(why != null)
         {
            trace("catch_battery_update refused: " + why + " (" + values + ")");
            return null;
         }
         var s:CatchBatteryState = new CatchBatteryState();
         s.own = int(values[0]);
         s.top = int(values[1]);
         s.target = int(values[2]);
         s.batteries = [];
         for(var i:int = 0; i < int(values[3]); i++)
         {
            s.batteries.push({x:Number(values[HEAD + 2 * i]),y:Number(values[HEAD + 2 * i + 1])});
         }
         return s;
      }

      // Why `values` are no state, null when they are one.
      private static function refusal(values:Array) : String
      {
         if(values == null || values.length < HEAD)
         {
            return "too few values";
         }
         for(var i:int = 0; i < values.length; i++)
         {
            if(!isFinite(Number(values[i])))
            {
               return "value " + i + " is no number";
            }
         }
         var target:Number = Number(values[2]);
         if(target < 1 || target > MOST_SECONDS || target != Math.floor(target))
         {
            return "the target";
         }
         for each(var held:Number in [Number(values[0]),Number(values[1])])
         {
            if(held < 0 || held > target || held != Math.floor(held))
            {
               return "a held time";
            }
         }
         if(Number(values[0]) > Number(values[1]))
         {
            return "the own over the top";
         }
         var count:Number = Number(values[3]);
         if(count < 0 || count > MOST_BATTERIES || count != Math.floor(count))
         {
            return "the batteries' count";
         }
         if(values.length < HEAD + 2 * count)
         {
            return "a battery's place";
         }
         return null;
      }

      // Seconds as the timer shows a time: m:ss.
      public static function clock(seconds:int) : String
      {
         var s:int = seconds % 60;
         return int(seconds / 60) + ":" + (s < 10 ? "0" : "") + s;
      }
   }
}
