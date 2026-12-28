package survarium.mission
{
   import flash.display.Sprite;
   import flash.text.TextField;
   import flash.text.TextFormatAlign;
   import scaleform.clik.constants.LayoutMode;
   import scaleform.clik.controls.ScrollingList;
   import survarium.controls.ResearchUnits;
   import survarium.data.LocalizationData;

   // A mission's page of the Tab list, under the list itself: the ground of the whole, in the left column the
   // present task and the others, or the open note, and in the right one what is left of the mission's time,
   // the keys that the squad holds and the list of its notes. The list over it has the map in the middle and
   // the players' own side in the right column (PlayerList.squadOnly). Its middle is the screen's.
   public class MissionTab extends Sprite
   {
      private static const GROUND_WIDE:int = 1760;
      private static const GROUND_HIGH:int = 564;

      // Both columns: how far their inner edge is from the middle, how wide they are, where they begin.
      private static const COLUMN_INNER:Number = 260;
      private static const COLUMN_WIDE:Number = MissionTaskColumn.WIDE;
      private static const COLUMN_TOP:Number = -244;

      // The rows of the list begin so far over the middle; the line under them leaves room for three.
      private static const ROWS_TOP:Number = -213;
      private static const LEAST_ROWS:int = 3;
      private static const LINE_LOWER:Number = 15;
      private static const LINE_ALPHA:Number = 0.28;
      private static const TIME_SIZE:Number = 20;
      private static const TIME_LOWER:Number = 9;
      // A row under the line, and where the notes' own line and list stand under the last one.
      private static const FACT_ROW:Number = 30;
      private static const NOTES_LINE:Number = 6;
      private static const NOTES_TOP:Number = 14;

      // The middle of the map's place in the Tab list (HUD.updateFullMinimapLayout), and how far over the
      // middle of the screen it stands.
      private static const MAP_MIDDLE_X:Number = 670;
      private static const MAP_MIDDLE_Y:Number = 475;
      private static const MAP_ABOVE:Number = 3;
      // How far the corner minimap at the screen's foot reaches from the left edge and from the bottom.
      private static const CORNER_ACROSS:Number = 286;
      private static const CORNER_UP:Number = 292;

      private var _list:SrvPlayerList;
      private var _hasList:Boolean = false;
      private var _column:MissionTaskColumn;
      private var _tasks:MissionTasks = new MissionTasks();
      // The goal's line and its task's number, -1 before the first.
      private var _line:String = "";
      private var _present:int = -1;
      private var _under:Sprite = new Sprite();
      private var _timeWord:TextField;
      private var _time:TextField;
      private var _letters:MissionLetters;
      private var _notes:MissionNotes = new MissionNotes();
      private var _noteList:MissionNoteList;
      // The rows of the keys that the squad holds, and their names.
      private var _have:Sprite = new Sprite();
      private var _keys:Array = [];
      private var _screenHeight:Number = 0;
      // Whether the corner minimap stands at the screen's foot.
      private var _cornerMap:Boolean = false;

      public function MissionTab(letters:MissionLetters, list:SrvPlayerList)
      {
         mouseEnabled = mouseChildren = false;
         visible = false;
         _list = list;
         _letters = letters;
         _noteList = new MissionNoteList(letters);
         _column = new MissionTaskColumn(letters);
         _column.x = -COLUMN_INNER - COLUMN_WIDE;
         _column.y = COLUMN_TOP;
         var ground:MissionGround = new MissionGround(GROUND_WIDE,GROUND_HIGH);
         ground.y = -GROUND_HIGH / 2;
         _timeWord = letters.field(TIME_SIZE,MissionLetters.GREY,TextFormatAlign.LEFT);
         _time = letters.field(TIME_SIZE,MissionLetters.WHITE,TextFormatAlign.LEFT);
         _timeWord.y = _time.y = TIME_LOWER;
         _under.x = COLUMN_INNER;
         line(_under,0);
         _under.addChild(_timeWord);
         _under.addChild(_time);
         _under.addChild(_have);
         _under.addChild(_noteList);
         _under.visible = false;
         addChild(ground);
         addChild(_column);
         addChild(_under);
      }

      public function get hasList() : Boolean
      {
         return _hasList;
      }

      // In a mission's mode the list belongs to this page (place); in any other the hud's layout places it,
      // and it has its own ground, its first child.
      public function set hasList(value:Boolean) : void
      {
         _hasList = value;
         _list.layoutData.alignH = _list.layoutData.alignV = value ? LayoutMode.ALIGN_NONE : LayoutMode.ALIGN_CENTER;
         _list.getChildAt(0).visible = !value;
         _list.players.squadOnly = value;
         held = _list.visible;
      }

      // Tab held.
      public function set held(value:Boolean) : void
      {
         var was:Boolean = visible;
         visible = _hasList && value;
         if(visible && !was)
         {
            _notes.shown();
            draw();
         }
         else if(!visible)
         {
            _notes.away();
         }
         if(visible)
         {
            var rows:ScrollingList = _list.players.team2list;
            _under.y = ROWS_TOP + Math.max(LEAST_ROWS,rows.dataProvider.length) * rows.rowHeight + LINE_LOWER;
         }
      }

      public function set cornerMap(value:Boolean) : void
      {
         _cornerMap = value;
      }

      // The present goal: its task's number and its line.
      public function goal(task:int, line:String) : void
      {
         _present = task;
         _line = line;
         draw();
      }

      public function task(told:MissionTask) : void
      {
         _tasks.tell(told);
         draw();
      }

      // A new match: no goal, no tasks, no notes and no keys.
      public function clear() : void
      {
         _tasks.clear();
         _notes.clear();
         _keys = [];
         goal(-1,"");
      }

      public function get notes() : MissionNotes
      {
         return _notes;
      }

      // The names of the keys that the squad holds and something still needs.
      public function set keys(names:Array) : void
      {
         _keys = names;
         draw();
      }

      // While Tab shows: the frame at `now`. False once the open note has nothing to wait for.
      public function look(now:Number) : Boolean
      {
         if(!visible)
         {
            return false;
         }
         if(_notes.look(now))
         {
            draw();
         }
         return _notes.awaitsReading;
      }

      // The page as things stand. The present task's name is its row's, the goal's line where no row is told.
      public function draw() : void
      {
         if(_notes.open != null)
         {
            _column.drawNote(_notes.open);
         }
         else
         {
            // on a narrow screen the column stands over the corner minimap and ends above it
            var overMap:Boolean = _cornerMap && x + _column.x < CORNER_ACROSS;
            _column.foot = overMap ? _screenHeight - CORNER_UP - (y + _column.y) : MissionTaskColumn.MOST;
            var present:MissionTask = _tasks.task(_present);
            var named:Boolean = _line.length > 0 && present != null;
            _column.draw(named ? present.title : _line,named ? present.asks : "",
               _tasks.listed(_line.length > 0 ? _present : -1));
         }
         drawFacts();
      }

      // In ms; NaN: the mission has no end.
      public function set timeLeft(ms:Number) : void
      {
         _under.visible = !isNaN(ms);
         var time:String = _under.visible ? ResearchUnits.timeText(ms) : "";
         if(time != _time.text)
         {
            _timeWord.text = LocalizationData.getName("st_srp_hud_time_left");
            _time.text = time;
            _time.x = Math.round(COLUMN_WIDE - _time.width);
         }
      }

      // Under the time: a row for each key that is held, then the notes under a line of their own.
      private function drawFacts() : void
      {
         _have.graphics.clear();
         while(_have.numChildren > 0)
         {
            _have.removeChildAt(0);
         }
         var y:Number = TIME_LOWER + FACT_ROW;
         for(var i:int = 0; i < _keys.length; i++, y += FACT_ROW)
         {
            if(i == 0)
            {
               fact(LocalizationData.getName("st_srp_hud_note_have"),MissionLetters.GREY,0,y);
            }
            var name:TextField = fact(_keys[i],MissionLetters.WHITE,0,y);
            name.x = Math.round(COLUMN_WIDE - name.width);
         }
         if(_notes.count > 0)
         {
            line(_have,y + NOTES_LINE);
         }
         _noteList.y = y + NOTES_TOP;
         _noteList.draw(_notes);
      }

      private function fact(words:String, colour:uint, x:Number, y:Number) : TextField
      {
         var made:TextField = _letters.field(TIME_SIZE,colour,TextFormatAlign.LEFT);
         made.text = words;
         made.x = x;
         made.y = y;
         _have.addChild(made);
         return made;
      }

      // The thin rule across the right column.
      private function line(on:Sprite, y:Number) : void
      {
         on.graphics.beginFill(MissionLetters.WHITE,LINE_ALPHA);
         on.graphics.drawRect(0,y,COLUMN_WIDE,1);
         on.graphics.endFill();
      }

      public function place(screenWidth:Number, screenHeight:Number) : void
      {
         x = Math.round(screenWidth / 2);
         y = Math.round(screenHeight / 2);
         _screenHeight = screenHeight;
         if(_hasList)
         {
            _list.x = x - MAP_MIDDLE_X;
            _list.y = y - MAP_MIDDLE_Y - MAP_ABOVE;
         }
      }
   }
}
