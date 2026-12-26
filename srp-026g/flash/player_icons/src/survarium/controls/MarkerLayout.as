package survarium.controls
{
   import flash.geom.Point;
   import flash.geom.Rectangle;

   // Where the words of the markers in the world go, so that no two lie over one another and none over what keeps its
   // place: from where each would stand and how large it is to how far it is moved. No pictures here.
   //
   // Words are placed one after another, the more important first; each at its home if that is free, else at the free
   // place nearest to it beside or past what is in the way. They stay where they are while that is free, and go home, or
   // nearer to it, only once that has been free with room to spare for a while, so that nothing comes and goes as the
   // player moves. A move is short and smooth; one that would cross something is made at once and faded in.
   //
   // Words that belong to something (`near`, a name to its arrow) stand no farther than REACH from it. With no free
   // place that near they are not shown: the less important make way, the more important having been placed first.
   public class MarkerLayout
   {
      // The room between words and what they are moved past, in pixels.
      private static const GAP:Number = 6;
      // The farthest words stand from the box they are `near`.
      public static const REACH:Number = 20;
      // A nearer place is taken once it has been free, with so much to spare, so long, and is so much nearer.
      private static const SPARE:Number = 6;
      public static const HOLD_MS:Number = 400;
      private static const WORTH:Number = 10;
      // A move is over in about three times this.
      private static const EASE_MS:Number = 60;
      public static const FADE_MS:Number = 150;
      // Sideways costs more than up or down: a name stays over its man, a distance under its pin.
      private static const SIDEWAYS:Number = 1.5;
      // How much staying near where the words were counts against being near home.
      private static const CONTINUITY:Number = 0.5;

      // By key: where the words were put, how far they have got, and since when a nearer place has been free.
      private var _kept:Object = {};
      private var _at:Number = NaN;

      // `items`: {key, rank, home: Rectangle, near: Rectangle or none}, a lower rank placed first; `blocks`: the boxes of
      // what stays where it is; `screen`: what words have to stay in, null: anywhere.
      // Gives each item `dx` and `dy` from its home and `shown`, 0 to 1.
      public function place(items:Array, blocks:Array, screen:Rectangle, now:Number) : void
      {
         var passed:Number = isNaN(_at) ? 0 : now - _at;
         _at = now;
         var kept:Object = {};
         var taken:Array = [];
         items.sort(function(a:Object, b:Object) : Number
         {
            return a.rank != b.rank ? a.rank - b.rank : a.key < b.key ? -1 : a.key > b.key ? 1 : 0;
         });
         for each(var item:Object in items)
         {
            var others:Array = blocks.concat(taken);
            var state:Object = _kept[item.key];
            if(state == null)
            {
               var first:Point = nearest(item,others,screen,null,0);
               state = first != null ? {to:first,at:first.clone(),calm:NaN,since:NaN,away:false}
                  : {to:new Point(),at:new Point(),calm:NaN,since:NaN,away:true};
            }
            else if(state.away)
            {
               comeBack(state,item,others,screen,now);
            }
            else
            {
               choose(state,item,others,screen,now);
               if(!state.away)
               {
                  move(state,item,others,passed,now);
               }
            }
            kept[item.key] = state;
            item.dx = state.at.x;
            item.dy = state.at.y;
            item.shown = state.away ? 0 : isNaN(state.since) ? 1 : Math.min(1,(now - state.since) / FADE_MS);
            if(state.away)
            {
               continue;
            }
            taken.push(moved(item.home,state.at));
            if(!state.at.equals(state.to))
            {
               taken.push(moved(item.home,state.to));
            }
         }
         _kept = kept;
      }

      public function clear() : void
      {
         _kept = {};
         _at = NaN;
      }

      private function choose(state:Object, item:Object, others:Array, screen:Rectangle, now:Number) : void
      {
         var home:Rectangle = item.home;
         if(!free(moved(home,state.to),others,screen,0) || !within(item,state.to))
         {
            var other:Point = nearest(item,others,screen,state.to,0);
            state.away = other == null;
            state.to = other != null ? other : state.to;
            state.calm = NaN;
            return;
         }
         var calm:Point = nearest(item,others,screen,null,SPARE);
         if(calm != null && cost(calm) < cost(state.to) - WORTH && free(moved(home,calm),others,screen,SPARE,item.near))
         {
            if(isNaN(state.calm))
            {
               state.calm = now;
            }
            else if(now - state.calm >= HOLD_MS)
            {
               state.to = calm;
               state.calm = NaN;
            }
         }
         else
         {
            state.calm = NaN;
         }
      }

      // Words that are away come back once a place has been free for them, with room to spare, a while.
      private function comeBack(state:Object, item:Object, others:Array, screen:Rectangle, now:Number) : void
      {
         var place:Point = nearest(item,others,screen,null,SPARE);
         if(place == null)
         {
            state.calm = NaN;
         }
         else if(isNaN(state.calm))
         {
            state.calm = now;
         }
         else if(now - state.calm >= HOLD_MS)
         {
            state.to = place;
            state.at = place.clone();
            state.calm = NaN;
            state.since = now;
            state.away = false;
         }
      }

      private function move(state:Object, item:Object, others:Array, passed:Number, now:Number) : void
      {
         var part:Number = 1 - Math.exp(-passed / EASE_MS);
         var next:Point = Point.interpolate(state.to,state.at,part);
         if(Point.distance(next,state.to) < 0.5)
         {
            next = state.to.clone();
         }
         if(!free(moved(item.home,next),others,null,0) || !within(item,next))
         {
            next = state.to.clone();
            state.since = now;
         }
         else if(!isNaN(state.since) && now - state.since >= FADE_MS)
         {
            state.since = NaN;
         }
         state.at = next;
      }

      // The free place nearest home, as how far from it; home itself where nothing is free, and null where the words
      // have to stay near something and cannot. Every free place next to what is in the way is tried: beside, over or
      // under each.
      private function nearest(item:Object, others:Array, screen:Rectangle, from:Point, spare:Number) : Point
      {
         var home:Rectangle = item.home;
         var across:Array = [0];
         var down:Array = [0];
         if(screen != null)
         {
            across.push(Math.max(screen.x - home.x,Math.min(0,screen.right - home.right)));
            down.push(Math.max(screen.y - home.y,Math.min(0,screen.bottom - home.bottom)));
         }
         var room:Number = GAP + spare;
         for each(var other:Rectangle in others)
         {
            across.push(Math.floor(other.x - room - home.right),Math.ceil(other.right + room - home.x));
            down.push(Math.floor(other.y - room - home.bottom),Math.ceil(other.bottom + room - home.y));
         }
         var found:Point = null;
         var least:Number = Number.POSITIVE_INFINITY;
         var at:Point = new Point();
         for each(var x:Number in across)
         {
            for each(var y:Number in down)
            {
               at.x = x;
               at.y = y;
               var price:Number = cost(at) + (from != null ? CONTINUITY * Point.distance(at,from) : 0);
               if(price < least && within(item,at) && free(moved(home,at),others,screen,spare,item.near))
               {
                  least = price;
                  found = at.clone();
               }
            }
         }
         return found != null || item.near != null ? found : new Point();
      }

      // Whether words moved so far are still near what they belong to.
      private static function within(item:Object, at:Point) : Boolean
      {
         if(item.near == null)
         {
            return true;
         }
         var box:Rectangle = moved(item.home,at);
         var near:Rectangle = item.near;
         var across:Number = Math.max(0,near.x - box.right,box.x - near.right);
         var down:Number = Math.max(0,near.y - box.bottom,box.y - near.bottom);
         return across * across + down * down <= REACH * REACH;
      }

      private static function cost(at:Point) : Number
      {
         return SIDEWAYS * Math.abs(at.x) + Math.abs(at.y);
      }

      private static function moved(home:Rectangle, by:Point) : Rectangle
      {
         return new Rectangle(home.x + by.x,home.y + by.y,home.width,home.height);
      }

      // Whether nothing is in the way of words there, with `spare` pixels round them; none is asked round their `own`,
      // which they stand right beside.
      private static function free(box:Rectangle, others:Array, screen:Rectangle, spare:Number, own:Rectangle = null) : Boolean
      {
         if(screen != null && (box.x < screen.x || box.y < screen.y || box.right > screen.right || box.bottom > screen.bottom))
         {
            return false;
         }
         for each(var other:Rectangle in others)
         {
            var room:Number = other == own ? 0 : spare;
            if(box.x - room < other.right && box.right + room > other.x && box.y - room < other.bottom
               && box.bottom + room > other.y)
            {
               return false;
            }
         }
         return true;
      }
   }
}
