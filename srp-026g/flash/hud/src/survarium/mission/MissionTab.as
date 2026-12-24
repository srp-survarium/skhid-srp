package survarium.mission
{
   import flash.display.Sprite;
   import flash.text.TextField;
   import flash.text.TextFormatAlign;
   import scaleform.clik.constants.LayoutMode;

   // A mission's page of the Tab list, under the list itself: the ground of the whole, and the present
   // goal in the left column. The list over it has the map in the middle and the players' own side in the
   // right column (PlayerList.squadOnly). Its middle is the screen's.
   public class MissionTab extends Sprite
   {
      private static const GROUND_WIDE:int = 1760;
      private static const GROUND_HIGH:int = 564;

      // Both columns: how far their inner edge is from the middle, how wide they are, where they begin.
      private static const COLUMN_INNER:Number = 260;
      private static const COLUMN_WIDE:Number = 392;
      private static const COLUMN_TOP:Number = -244;
      private static const GOAL_SIZE:Number = 28;

      // The middle of the map's place in the Tab list (HUD.updateFullMinimapLayout), and how far over the
      // middle of the screen it stands.
      private static const MAP_MIDDLE_X:Number = 670;
      private static const MAP_MIDDLE_Y:Number = 475;
      private static const MAP_ABOVE:Number = 3;

      private var _list:SrvPlayerList;
      private var _hasList:Boolean = false;
      private var _goal:TextField;

      public function MissionTab(letters:MissionLetters, list:SrvPlayerList)
      {
         mouseEnabled = mouseChildren = false;
         visible = false;
         _list = list;
         _goal = letters.field(GOAL_SIZE,MissionLetters.WHITE,TextFormatAlign.LEFT);
         _goal.x = -COLUMN_INNER - COLUMN_WIDE;
         _goal.y = COLUMN_TOP;
         var ground:MissionGround = new MissionGround(GROUND_WIDE,GROUND_HIGH);
         ground.y = -GROUND_HIGH / 2;
         addChild(ground);
         addChild(_goal);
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
      }

      public function set goal(text:String) : void
      {
         MissionLetters.fill(_goal,text,COLUMN_WIDE);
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
