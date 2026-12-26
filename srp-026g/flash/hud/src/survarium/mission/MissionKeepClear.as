package survarium.mission
{
   import flash.display.DisplayObject;
   import flash.display.DisplayObjectContainer;
   import flash.events.Event;
   import flash.geom.Point;
   import flash.geom.Rectangle;
   import flash.text.TextField;
   import flash.text.TextLineMetrics;

   // Where this movie has words on the screen that the markers in the world keep off: told to the game, which tells
   // the player icons movie (exe patch 602), as `srp_mission_keep`, the screen's width and height and then x, y, width
   // and height of each box, in the screen's pixels. Looked at each frame from the mission's first line on, and told
   // on a change. While the Tab sheet is open (`covered`) a screen of no size is told: no words of the world are drawn.
   public class MissionKeepClear
   {
      public static const MOST:int = 8;

      private var _from:DisplayObject;
      // The things whose words are kept clear, a box for each.
      private var _words:Array;
      private var _tell:Function;
      private var _told:String = "";
      private var _on:Boolean = false;
      private var _covered:Boolean = false;

      public function MissionKeepClear(from:DisplayObject, words:Array, tell:Function)
      {
         _from = from;
         _words = words;
         _tell = tell;
      }

      public function also(words:DisplayObject) : void
      {
         _words.push(words);
      }

      public function set covered(value:Boolean) : void
      {
         _covered = value;
      }

      public function start() : void
      {
         if(!_on)
         {
            _on = true;
            _from.addEventListener(Event.ENTER_FRAME,this.look);
         }
      }

      // The match is over: nothing is kept clear any more.
      public function stop() : void
      {
         _from.removeEventListener(Event.ENTER_FRAME,this.look);
         _on = false;
         _covered = false;
         say([]);
         _told = "";
      }

      private function look(event:Event) : void
      {
         if(_from.stage == null)
         {
            return;
         }
         if(_covered)
         {
            tellOnChange([0,0],"covered");
            return;
         }
         var boxes:Array = [];
         for each(var words:DisplayObject in _words)
         {
            var box:Rectangle = shownWords(words);
            if(box != null && boxes.length < MOST)
            {
               boxes.push(box);
            }
         }
         say(boxes);
      }

      private function say(boxes:Array) : void
      {
         if(_from.stage == null || boxes.length == 0 && _told.length == 0)
         {
            return;
         }
         var values:Array = [_from.stage.stageWidth,_from.stage.stageHeight];
         for each(var box:Rectangle in boxes)
         {
            values.push(Math.floor(box.x),Math.floor(box.y),Math.ceil(box.width),Math.ceil(box.height));
         }
         tellOnChange(values,boxes.length == 0 ? "" : values.join(" "));
      }

      private function tellOnChange(values:Array, said:String) : void
      {
         if(said != _told)
         {
            _told = said;
            _tell(["srp_mission_keep"].concat(values));
         }
      }

      // The box round the letters of `thing` that are on the screen; null: none.
      public static function shownWords(thing:DisplayObject) : Rectangle
      {
         return shows(thing) ? wordsOf(thing) : null;
      }

      // Whether it is on the screen, with all it stands in.
      private static function shows(thing:DisplayObject) : Boolean
      {
         for(var one:DisplayObject = thing; one != null; one = one.parent)
         {
            if(!one.visible || one.alpha < 0.05)
            {
               return false;
            }
         }
         return thing.stage != null;
      }

      // The box round the letters of every text that shows in it, on the screen; null: none.
      private static function wordsOf(thing:DisplayObject) : Rectangle
      {
         var field:TextField = thing as TextField;
         if(field != null)
         {
            return lettersOf(field);
         }
         var box:Rectangle = null;
         var holder:DisplayObjectContainer = thing as DisplayObjectContainer;
         for(var i:int = 0; holder != null && i < holder.numChildren; i++)
         {
            var child:DisplayObject = holder.getChildAt(i);
            var more:Rectangle = child != null && child.visible && child.alpha >= 0.05 ? wordsOf(child) : null;
            if(more != null)
            {
               box = box == null ? more : box.union(more);
            }
         }
         return box;
      }

      private static function lettersOf(field:TextField) : Rectangle
      {
         var box:Rectangle = null;
         var top:Number = 2;
         for(var i:int = 0; field.length > 0 && i < field.numLines; i++)
         {
            var line:TextLineMetrics = field.getLineMetrics(i);
            if(line.width > 0)
            {
               var from:Point = field.localToGlobal(new Point(line.x,top));
               var to:Point = field.localToGlobal(new Point(line.x + line.width,top + line.height));
               var more:Rectangle = new Rectangle(from.x,from.y,to.x - from.x,to.y - from.y);
               box = box == null ? more : box.union(more);
            }
            top += line.height + line.leading;
         }
         return box;
      }
   }
}
