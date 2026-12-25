package survarium.mission
{
   import flash.display.Sprite;
   import flash.text.TextField;
   import flash.text.TextFormatAlign;
   import scaleform.clik.constants.LayoutMode;
   import scaleform.clik.controls.ScrollingList;
   import survarium.controls.ResearchUnits;
   import survarium.data.LocalizationData;

   // A mission's page of the Tab list, under the list itself: the ground of the whole, the present task and
   // the others in the left column, and in the right one what is left of the mission's time. The list over it
   // has the map in the middle and the players' own side in the right column (PlayerList.squadOnly). Its
   // middle is the screen's.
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

      // The middle of the map's place in the Tab list (HUD.updateFullMinimapLayout), and how far over the
      // middle of the screen it stands.
      private static const MAP_MIDDLE_X:Number = 670;
      private static const MAP_MIDDLE_Y:Number = 475;
      private static const MAP_ABOVE:Number = 3;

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

      public function MissionTab(letters:MissionLetters, list:SrvPlayerList)
      {
         mouseEnabled = mouseChildren = false;
         visible = false;
         _list = list;
         _column = new MissionTaskColumn(letters);
         _column.x = -COLUMN_INNER - COLUMN_WIDE;
         _column.y = COLUMN_TOP;
         var ground:MissionGround = new MissionGround(GROUND_WIDE,GROUND_HIGH);
         ground.y = -GROUND_HIGH / 2;
         _timeWord = letters.field(TIME_SIZE,MissionLetters.GREY,TextFormatAlign.LEFT);
         _time = letters.field(TIME_SIZE,MissionLetters.WHITE,TextFormatAlign.LEFT);
         _timeWord.y = _time.y = TIME_LOWER;
         _under.x = COLUMN_INNER;
         _under.graphics.beginFill(MissionLetters.WHITE,LINE_ALPHA);
         _under.graphics.drawRect(0,0,COLUMN_WIDE,1);
         _under.graphics.endFill();
         _under.addChild(_timeWord);
         _under.addChild(_time);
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
         visible = _hasList && value;
         if(visible)
         {
            var rows:ScrollingList = _list.players.team2list;
            _under.y = ROWS_TOP + Math.max(LEAST_ROWS,rows.dataProvider.length) * rows.rowHeight + LINE_LOWER;
         }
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

      // A new match: no goal and no tasks.
      public function clear() : void
      {
         _tasks.clear();
         goal(-1,"");
      }

      // The left column as things stand. The present task's name is its row's, the goal's line where no row
      // is told.
      public function draw() : void
      {
         var present:MissionTask = _tasks.task(_present);
         var named:Boolean = _line.length > 0 && present != null;
         _column.draw(named ? present.title : _line,named ? present.asks : "",
            _tasks.listed(_line.length > 0 ? _present : -1));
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

      public function place(screenWidth:Number, screenHeight:Number) : void
      {
         x = Math.round(screenWidth / 2);
         y = Math.round(screenHeight / 2);
         if(_hasList)
         {
            _list.x = x - MAP_MIDDLE_X;
            _list.y = y - MAP_MIDDLE_Y - MAP_ABOVE;
         }
      }
   }
}
