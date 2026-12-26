package
{
   import flash.geom.Rectangle;
   import flash.system.ApplicationDomain;

   // Where the words of the markers go (MarkerLayout in the player icons movie), by itself: nothing lies on anything,
   // the more important stays at home, and words neither jump about nor come and go at an edge. Frames of 20 and of
   // 25 ms.
   public class LayoutCheck
   {
      private var _class:Class;
      private var _fail:Function;
      private var _screen:Rectangle = new Rectangle(0,0,640,320);

      public function LayoutCheck(domain:ApplicationDomain, fail:Function)
      {
         _class = domain.getDefinition("survarium.controls::MarkerLayout") as Class;
         _fail = fail;
      }

      public function run() : void
      {
         for each(var frame:int in [20,25])
         {
            apart(frame);
            stays(frame);
            steady(frame);
            near(frame);
         }
      }

      private function apart(frame:int) : void
      {
         var layout:* = new _class();
         var items:Array = [];
         for(var i:int = 0; i < 6; i++)
         {
            items.push({key:"k" + i,rank:i,home:new Rectangle(300 + i,150 + i,80,20)});
         }
         var block:Rectangle = new Rectangle(280,175,120,30);
         for(var now:int = 0; now <= 1000; now += frame)
         {
            layout.place(items.concat(),[block],_screen,now);
         }
         var boxes:Array = items.map(box);
         boxes.push(block);
         for(i = 1; i < boxes.length; i++)
         {
            for(var other:int = 0; other < i; other++)
            {
               check(frame + " ms: words " + i + " lie on " + other,!boxes[i].intersects(boxes[other]) || i == 6 && other == 0);
            }
         }
         check(frame + " ms: words out of the screen",items.every(function(item:Object, i:int, all:Array) : Boolean
         {
            return _screen.containsRect(box(item,0,null));
         }));
      }

      // A name stands near its arrow or not at all: with no place that near it is not shown, and comes back once one
      // has been free a while.
      private function near(frame:int) : void
      {
         var layout:* = new _class();
         var arrow:Rectangle = new Rectangle(296,160,28,20);
         var name:Object = {key:"n",rank:3,home:new Rectangle(280,140,60,20),near:arrow};
         var small:Rectangle = new Rectangle(300,138,30,14);
         layout.place([name],[arrow,small],_screen,0);
         check(frame + " ms: a name moved stands near its arrow",name.shown == 1 && distance(box(name,0,null),arrow) <= 20);
         var wall:Rectangle = new Rectangle(180,80,260,180);
         var now:int = frame;
         layout.place([name],[arrow,wall],_screen,now);
         check(frame + " ms: a name with no place near is not shown",name.shown == 0);
         var seen:int = -1;
         for(var freed:int = now; now <= freed + 1000; )
         {
            now += frame;
            layout.place([name],[arrow],_screen,now);
            if(seen < 0 && name.shown > 0)
            {
               seen = now - freed;
            }
         }
         check(frame + " ms: it comes back after a while, whole and at home " + seen,seen >= 400 && name.shown == 1 && name.dx == 0 && name.dy == 0);
      }

      private static function distance(one:Rectangle, other:Rectangle) : Number
      {
         var across:Number = Math.max(0,other.x - one.right,one.x - other.right);
         var down:Number = Math.max(0,other.y - one.bottom,one.y - other.bottom);
         return Math.sqrt(across * across + down * down);
      }

      // The more important words keep their place; the others go home once the way is free a while, not at once.
      private function stays(frame:int) : void
      {
         var layout:* = new _class();
         var first:Object = {key:"a",rank:0,home:new Rectangle(100,100,80,20)};
         var second:Object = {key:"b",rank:1,home:new Rectangle(110,105,80,20)};
         layout.place([first,second],[],_screen,0);
         check(frame + " ms: the more important words stay home",first.dx == 0 && first.dy == 0);
         check(frame + " ms: the others are moved",second.dx != 0 || second.dy != 0);
         var away:Number = second.dy;
         var now:int = frame;
         for(; now < 300; now += frame)
         {
            layout.place([second],[],_screen,now);
         }
         check(frame + " ms: words that were moved go back at once",second.dy == away);
         for(; now < 2000; now += frame)
         {
            layout.place([second],[],_screen,now);
         }
         check(frame + " ms: words stay away from a free home",second.dx == 0 && second.dy == 0);
      }

      // Something that goes to and fro at the edge of the words moves them once, not every time.
      private function steady(frame:int) : void
      {
         var layout:* = new _class();
         var item:Object = {key:"a",rank:0,home:new Rectangle(100,100,80,20)};
         var moves:int = 0;
         var last:Number = 0;
         for(var now:int = 0; now < 4000; now += frame)
         {
            var reaches:Boolean = int(now / 100) % 2 == 0;
            layout.place([item],[new Rectangle(reaches ? 175 : 182,100,40,20)],_screen,now);
            if(now >= 1000 && item.dx + item.dy != last) moves++;
            last = item.dx + item.dy;
         }
         check(frame + " ms: words move " + moves + " times at an edge",moves == 0);
      }

      private function box(item:Object, i:int, all:Array) : Rectangle
      {
         return new Rectangle(item.home.x + item.dx,item.home.y + item.dy,item.home.width,item.home.height);
      }

      private function check(what:String, holds:Boolean) : void
      {
         if(!holds)
         {
            _fail("layout: " + what);
         }
      }
   }
}
