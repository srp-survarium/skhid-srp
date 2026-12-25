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
   // boxes. The done ones that do not fit fold into one row, so the column never leaves the page's ground.
   public class MissionTaskColumn extends Sprite
   {
      public static const WIDE:Number = 392;
      // How far down the column a row may end.
      private static const HIGH:Number = 488;

      private static const NAME_SIZE:Number = 28;
      private static const ASKS_SIZE:Number = 21;
      private static const ASKS_COLOUR:uint = 0xD5DAD7;
      private static const ROW_SIZE:Number = 20;
      private static const LINE_ALPHA:Number = 0.28;
      // Under a row's text, before the next row.
      private static const GAP:Number = 4;
      // A row's text begins so far right of its box.
      private static const INDENT:Number = 31;
      // Between a row's text and what stands at its end, and between the two things there.
      private static const APART:Number = 10;
      private static const BETWEEN:Number = 14;
      private static const CROSS:Number = 9;
      private static const CROSS_COLOUR:uint = 0xB4BBB8;

      private static const BOX_DONE:BitmapData = new MissionBoxDone();
      private static const BOX_OPEN:BitmapData = new MissionBoxOpen();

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
         // what the folded row takes, a line of one
         var probe:TextField = _letters.field(ROW_SIZE,MissionLetters.WHITE,TextFormatAlign.LEFT);
         probe.text = "0";
         var folded:Number = probe.height + GAP;
         for(var i:int = 0; i < tasks.length; i++)
         {
            var task:MissionTask = tasks[i];
            var words:TextField = rowOf(task,y);
            var step:Number = words.height + GAP;
            // a done one that leaves no room for itself and, with others after it, for the folded row: it and all
            // after it are told in that one row
            if(task.done && y + step + (i < tasks.length - 1 ? folded : 0) > HIGH)
            {
               removeChild(words.parent);
               var more:Boolean = i > 0 && MissionTask(tasks[i - 1]).done;
               var told:String = LocalizationData.getName(more ? "st_srp_hud_tasks_more_done" : "st_srp_hud_tasks_done");
               addRow(MissionLetters.filled(told,String(tasks.length - i)),true,false,"","",y);
               return;
            }
            y += step;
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

      private function rowOf(task:MissionTask, y:Number) : TextField
      {
         var optional:String = task.optional ? LocalizationData.getName("st_srp_hud_task_optional") : "";
         return addRow(task.title,task.done,task.failed,optional,task.count,y);
      }

      // A row: the box, the text, and at the column's end the word of an extra task and a counted one's count.
      // Gives back its text.
      private function addRow(text:String, done:Boolean, failed:Boolean, optional:String, count:String, y:Number) : TextField
      {
         var row:Sprite = new Sprite();
         row.y = Math.round(y);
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
               var side:TextField = _letters.field(ROW_SIZE,MissionLetters.SOFT,TextFormatAlign.LEFT);
               side.text = end;
               side.x = Math.round(right - side.width);
               row.addChild(side);
               right = side.x - BETWEEN;
            }
         }
         var most:Number = right < WIDE ? right + BETWEEN - APART - INDENT : WIDE - INDENT;
         var words:TextField = _letters.field(ROW_SIZE,done || failed ? MissionLetters.GREY : MissionLetters.WHITE,
            TextFormatAlign.LEFT);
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
