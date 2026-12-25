package survarium.mission
{
   import flash.display.Bitmap;
   import flash.display.BitmapData;
   import flash.display.Shape;
   import flash.display.Sprite;
   import flash.text.TextField;
   import flash.text.TextFormatAlign;
   import survarium.data.LocalizationData;

   // The left column of Tab's page: the present task's name and what it asks, then the tasks with their
   // boxes. Every optional and every counted task has its own row whatever its state; so that the column
   // never leaves the page's ground, done main tasks fold into one row, then the column takes the ground's
   // free height, and then its rows stand closer.
   public class MissionTaskColumn extends Sprite
   {
      public static const WIDE:Number = 392;
      // How far down the column a row may end before done main tasks fold, and how far it may at most.
      private static const HIGH:Number = 488;
      public static const MOST:Number = 520;

      private static const NAME_SIZE:Number = 28;
      private static const ASKS_SIZE:Number = 21;
      private static const ASKS_COLOUR:uint = 0xD5DAD7;
      private static const ROW_SIZE:Number = 20;
      private static const LINE_ALPHA:Number = 0.28;
      // Under a row's text, before the next row: as a rule, and at the closest.
      private static const GAP:Number = 4;
      private static const LEAST_GAP:Number = -2;
      // A row's text begins so far right of its box.
      private static const INDENT:Number = 31;
      // Between a row's text and what stands at its end, and between the two things there.
      private static const APART:Number = 10;
      private static const BETWEEN:Number = 14;
      private static const CROSS:Number = 9;
      private static const CROSS_COLOUR:uint = 0xB4BBB8;

      private static const BOX_DONE:BitmapData = new MissionBoxDone();
      private static const BOX_OPEN:BitmapData = new MissionBoxOpen();

      // How far down the column may reach where something else of the screen is under it.
      public var foot:Number = MOST;

      private var _letters:MissionLetters;

      public function MissionTaskColumn(letters:MissionLetters)
      {
         _letters = letters;
      }

      // A note in the task's place: its name and what is written in it.
      public function drawNote(note:MissionNote) : void
      {
         clear();
         var y:Number = wrapped(note.title,NAME_SIZE,MissionLetters.WHITE,0).height + 3;
         wrapped(note.words,ASKS_SIZE,ASKS_COLOUR,y);
      }

      // `name` and `asks` of the present task ("" for none of either), and the tasks listed under them.
      public function draw(name:String, asks:String, tasks:Array) : void
      {
         clear();
         var y:Number = 0;
         if(name.length > 0)
         {
            y += wrapped(name,NAME_SIZE,MissionLetters.WHITE,y).height + 1;
         }
         if(asks.length > 0)
         {
            y += wrapped(asks,ASKS_SIZE,ASKS_COLOUR,y).height;
         }
         if(tasks.length == 0)
         {
            return;
         }
         if(y > 0)
         {
            y += 10;
            var line:Shape = new Shape();
            line.graphics.beginFill(MissionLetters.WHITE,LINE_ALPHA);
            line.graphics.drawRect(0,0,WIDE,1);
            line.graphics.endFill();
            line.y = Math.round(y);
            addChild(line);
            y += 9;
         }
         addRows(tasks,y);
      }

      // The tasks' rows from `top` down.
      private function addRows(tasks:Array, top:Number) : void
      {
         // the words of each task's row
         var rows:Array = [];
         // the rows that may fold, the longest done first: the list has the last done first
         var foldable:Array = [];
         for(var i:int = 0; i < tasks.length; i++)
         {
            var task:MissionTask = tasks[i];
            rows.push(rowOf(task));
            if(task.done && !task.optional && task.count.length == 0)
            {
               foldable.unshift(i);
            }
         }
         // what the folded row takes, a line of one
         var probe:TextField = _letters.field(ROW_SIZE,MissionLetters.WHITE,TextFormatAlign.LEFT);
         probe.text = "0";
         var folds:int = foldsFor(rows,foldable,probe.height,HIGH - top);
         var done:Boolean = false;
         var folded:Array = foldable.slice(0,folds);
         var shown:Array = [];
         for(i = 0; i < rows.length; i++)
         {
            if(folded.indexOf(i) >= 0)
            {
               removeChild(rows[i].parent);
               continue;
            }
            shown.push(rows[i]);
            done = done || MissionTask(tasks[i]).done;
         }
         if(folds > 0)
         {
            var told:String = LocalizationData.getName(done ? "st_srp_hud_tasks_more_done" : "st_srp_hud_tasks_done");
            shown.push(addRow(MissionLetters.filled(told,String(folds)),true,false,"",""));
         }
         stack(shown,top);
      }

      // How many of `foldable` fold: the fewest with which the rows end within `room`, else the fewest
      // with which they are the least high.
      private function foldsFor(rows:Array, foldable:Array, folded:Number, room:Number) : int
      {
         var high:Number = 0;
         for each(var words:TextField in rows)
         {
            high += words.height + GAP;
         }
         var best:int = 0;
         var least:Number = high;
         for(var folds:int = 1; folds <= foldable.length && least > room; folds++)
         {
            high -= rows[foldable[folds - 1]].height + GAP;
            var told:Number = high + folded + GAP;
            if(told < least)
            {
               best = folds;
               least = told;
            }
         }
         return best;
      }

      // The rows one under another, closer where they would end under the column's foot.
      private function stack(shown:Array, top:Number) : void
      {
         var high:Number = 0;
         for each(var words:TextField in shown)
         {
            high += words.height;
         }
         var gap:Number = GAP;
         if(shown.length > 1)
         {
            var free:Number = Math.min(MOST,foot) - top - high;
            gap = Math.max(LEAST_GAP,Math.min(GAP,Math.floor(free / (shown.length - 1))));
         }
         var y:Number = top;
         for each(words in shown)
         {
            words.parent.y = Math.round(y);
            y += words.height + gap;
         }
      }

      private function clear() : void
      {
         while(numChildren > 0)
         {
            removeChildAt(0);
         }
      }

      private function wrapped(text:String, size:Number, colour:uint, y:Number) : TextField
      {
         var made:TextField = _letters.field(size,colour,TextFormatAlign.LEFT);
         MissionLetters.fill(made,text,WIDE);
         made.y = Math.round(y);
         addChild(made);
         return made;
      }

      private function rowOf(task:MissionTask) : TextField
      {
         var optional:String = task.optional ? LocalizationData.getName("st_srp_hud_task_optional") : "";
         return addRow(task.title,task.done,task.failed,optional,task.count);
      }

      // A row: the box, the text, and at the column's end the word of an extra task and a counted one's count.
      // They are dimmed with a task that has ended. Gives back its text.
      private function addRow(text:String, done:Boolean, failed:Boolean, optional:String, count:String) : TextField
      {
         var row:Sprite = new Sprite();
         var colour:uint = done || failed ? MissionLetters.GREY : MissionLetters.WHITE;
         var endColour:uint = done || failed ? MissionLetters.GREY : MissionLetters.SOFT;
         var box:Bitmap = new Bitmap(done ? BOX_DONE : BOX_OPEN,"auto",true);
         box.y = 4;
         row.addChild(box);
         if(failed)
         {
            row.addChild(cross());
         }
         var right:Number = WIDE;
         for each(var end:String in [count,optional])
         {
            if(end.length > 0)
            {
               var side:TextField = _letters.field(ROW_SIZE,endColour,TextFormatAlign.LEFT);
               side.text = end;
               side.x = Math.round(right - side.width);
               row.addChild(side);
               right = side.x - BETWEEN;
            }
         }
         var most:Number = right < WIDE ? right + BETWEEN - APART - INDENT : WIDE - INDENT;
         var words:TextField = _letters.field(ROW_SIZE,colour,TextFormatAlign.LEFT);
         MissionLetters.fill(words,text,most);
         words.x = INDENT;
         row.addChild(words);
         addChild(row);
         return words;
      }

      private function cross() : Shape
      {
         var drawn:Shape = new Shape();
         drawn.graphics.lineStyle(2.2,CROSS_COLOUR);
         drawn.graphics.moveTo(0,0);
         drawn.graphics.lineTo(CROSS,CROSS);
         drawn.graphics.moveTo(CROSS,0);
         drawn.graphics.lineTo(0,CROSS);
         drawn.x = 5;
         drawn.y = 9;
         drawn.filters = MissionLetters.edge();
         return drawn;
      }
   }
}
