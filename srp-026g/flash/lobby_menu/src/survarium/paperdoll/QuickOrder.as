package survarium.paperdoll
{
   // A kit's quick keys (docs/notes/quick-slots.md, "Any place on any key"): the crate
   // srp-026g/crates/quick-order's rule, line for line. An order is six place codes, key 1 first
   // (0 no place; 1..6 the pockets, 8..13 the containers), none twice; srp keeps it as one number
   // (code), the match gets it, exe patch 256 maps the keys by it.
   public class QuickOrder
   {
      public static const KEYS:int = 6;

      // The worn oxygen tank's code until it lost its quick key (2026-12-09): read as no place.
      private static const OLD_TANK:int = 7;

      private static const CODES:int = 14;

      public function QuickOrder()
      {
         super();
      }

      public static function pocket(index:int) : int
      {
         return 1 + index;
      }

      public static function container(index:int) : int
      {
         return 8 + index;
      }

      // No place named: the game's own order.
      public static function none() : Array
      {
         return [0,0,0,0,0,0];
      }

      // The order a number is (Order::of_code); none for one that is no order.
      public static function ofCode(code:Number) : Array
      {
         var keys:Array = [];
         var rest:Number = Math.floor(code);
         if(rest < 0)
         {
            return null;
         }
         for(var k:int = 0; k < KEYS; k++)
         {
            var digit:int = int(rest % CODES);
            rest = Math.floor(rest / CODES);
            if(digit == OLD_TANK)
            {
               digit = 0;
            }
            if(digit != 0 && keys.indexOf(digit) >= 0)
            {
               return null;
            }
            keys.push(digit);
         }
         return rest == 0 ? keys : null;
      }

      // Its number (Order::code).
      public static function code(order:Array) : Number
      {
         var out:Number = 0;
         for(var k:int = KEYS - 1; k >= 0; k--)
         {
            out = out * CODES + int(order[k]);
         }
         return out;
      }

      // What each key uses among `present`, the kit's places in the game's order (codes; 0 a place
      // no order names): the index in `present` of the key's place, -1 none (Order::keys). A key
      // keeps the place it names while `present` has it; each other entry takes the first free key.
      public static function keys(order:Array, present:Array) : Array
      {
         var n:int = Math.min(KEYS,present.length);
         var out:Array = [];
         var k:int;
         var at:int;
         for(k = 0; k < KEYS; k++)
         {
            out.push(-1);
            if(int(order[k]) == 0)
            {
               continue;
            }
            for(at = 0; at < n; at++)
            {
               if(int(present[at]) == int(order[k]))
               {
                  out[k] = at;
                  break;
               }
            }
         }
         for(at = 0; at < n; at++)
         {
            if(out.indexOf(at) >= 0)
            {
               continue;
            }
            var free:int = out.indexOf(-1);
            if(free >= 0)
            {
               out[free] = at;
            }
         }
         return out;
      }

      // The order after `present[at]` is given key `key` (Order::picked): the keys as they are, the
      // place that had `key` taking `present[at]`'s; each present place named, the rest none.
      public static function picked(order:Array, present:Array, at:int, key:int) : Array
      {
         var now:Array = keys(order,present);
         var from:int = now.indexOf(at);
         if(from < 0 || key < 0 || key >= KEYS || int(present[at]) == 0)
         {
            return order;
         }
         var places:Array = [];
         for(var k:int = 0; k < KEYS; k++)
         {
            places.push(now[k] >= 0 ? int(present[now[k]]) : 0);
         }
         var held:int = places[key];
         places[key] = places[from];
         places[from] = held;
         return places;
      }
   }
}
