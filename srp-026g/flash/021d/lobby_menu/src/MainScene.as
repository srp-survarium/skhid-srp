package
{
   import flash.display.DisplayObjectContainer;
   import flash.display.MovieClip;
   import scaleform.clik.layout.Layout;
   
   public class MainScene
   {
      
      public static var isShift:Boolean;
      
      public static var stage:DisplayObjectContainer;
      
      public static var activeWindow:MovieClip;
      
      public static var activePop:MovieClip;
      
      public static var layout:Layout;
      
      public static var relocateItem:Function;
      
      public static var scaleFactor:Number;
      
      public function MainScene()
      {
         super();
      }
      
      public static function get stageWidth() : Number
      {
         return stage.stage.stageWidth / stage.scaleX;
      }
      
      public static function get stageHeight() : Number
      {
         return stage.stage.stageHeight / stage.scaleY;
      }
   }
}

