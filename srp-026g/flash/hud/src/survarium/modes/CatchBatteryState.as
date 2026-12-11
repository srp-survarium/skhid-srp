package survarium.modes
{
   // Catch the Artifact (mode 19, docs/notes/catch-the-battery.md "The hud and the messages"): one
   // root.catch_battery_update, parsed once (parse: null for a call outside the contract's domains):
   // the viewed place's held seconds, the most of any place, the target, the lying artefacts (pos_x
   // = x, pos_y = -z, as the game's minimap objects) and the ms until each returns elsewhere, then
   // the carried artefacts' carriers (roster places).
   public class CatchBatteryState
   {
      // own, top, target, count, a return's whole ms; then three numbers an artefact: x, y, ms left;
      // then the carried count and a roster place a carried artefact
      public static const HEAD:int = 5;

      // The most artefacts a match plays (a config's victory_items_count, the rule's MAX_BATTERIES).
      public static const MOST_BATTERIES:int = 3;

      public static const CARRIED:int = HEAD + 3 * MOST_BATTERIES;

      public static const VALUES:int = CARRIED + 1 + MOST_BATTERIES;

      // The roster's places (0..19).
      public static const PLACES:int = 20;

      // The longest goal the rule takes, s (catch_battery_rule::Limits); its longest return too.
      public static const MOST_SECONDS:int = 3600;

      public var own:int;
      public var top:int;
      public var target:int;
      // A lying battery's whole time before it returns (return_after_s), ms; 0 while none returns
      // (before play, once the match is decided).
      public var returnWhole:Number;
      // {x, y, left: ms until it returns at `received`, 0 with returnWhole}
      public var batteries:Array;

      // The roster places that carry an artefact now, each once.
      public var carriers:Array;

      // getTimer() when the call came: the returns count down from it.
      public var received:int;

      public function CatchBatteryState()
      {
         super();
      }

      public static function parse(values:Array, now:int) : CatchBatteryState
      {
         var why:String = refusal(values);
         if(why != null)
         {
            trace("catch_battery_update refused: " + why + " (" + values + ")");
            return null;
         }
         var s:CatchBatteryState = new CatchBatteryState();
         s.received = now;
         s.own = int(values[0]);
         s.top = int(values[1]);
         s.target = int(values[2]);
         s.returnWhole = Number(values[4]);
         s.batteries = [];
         for(var i:int = 0; i < int(values[3]); i++)
         {
            var at:int = HEAD + 3 * i;
            s.batteries.push({x:Number(values[at]),y:Number(values[at + 1]),left:Number(values[at + 2])});
         }
         s.carriers = [];
         for(i = 0; i < int(values[CARRIED]); i++)
         {
            s.carriers.push(int(values[CARRIED + 1 + i]));
         }
         return s;
      }

      // Why `values` are no state, null when they are one.
      private static function refusal(values:Array) : String
      {
         if(values == null || values.length != VALUES)
         {
            return (values == null ? 0 : values.length) + " values";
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
         var whole:Number = Number(values[4]);
         if(whole < 0 || whole > MOST_SECONDS * 1000 || whole != Math.floor(whole))
         {
            return "a return's whole time";
         }
         for(i = 0; i < MOST_BATTERIES; i++)
         {
            var at:int = HEAD + 3 * i;
            var left:Number = Number(values[at + 2]);
            // a battery past the count: nothing
            if(i >= count && (Number(values[at]) != 0 || Number(values[at + 1]) != 0 || left != 0))
            {
               return "battery " + i + " past the count";
            }
            if(left < 0 || left > whole || left != Math.floor(left))
            {
               return "battery " + i + "'s return";
            }
         }
         var carried:Number = Number(values[CARRIED]);
         if(carried < 0 || carried != Math.floor(carried) || count + carried > MOST_BATTERIES)
         {
            return "the carried count";
         }
         var seen:Object = {};
         for(i = 0; i < MOST_BATTERIES; i++)
         {
            var place:Number = Number(values[CARRIED + 1 + i]);
            if(i >= carried)
            {
               if(place != 0)
               {
                  return "carrier " + i + " past the count";
               }
               continue;
            }
            if(place < 0 || place >= PLACES || place != Math.floor(place) || seen[place])
            {
               return "carrier " + i;
            }
            seen[place] = true;
         }
         return null;
      }

      public function get returning() : Boolean
      {
         return this.returnWhole > 0;
      }

      // ms until `battery` (one of batteries) returns at `now` (getTimer()), from the call's own.
      public function leftAt(battery:Object, now:int) : Number
      {
         return Math.max(0,battery.left - (now - this.received));
      }

      // Seconds as the timer shows a time: m:ss.
      public static function clock(seconds:int) : String
      {
         var s:int = seconds % 60;
         return int(seconds / 60) + ":" + (s < 10 ? "0" : "") + s;
      }
   }
}
