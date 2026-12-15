package survarium.controls
{
   import flash.display.MovieClip;
   import flash.display.Sprite;
   
   public class PanelBackground extends MovieClip
   {
      
      public var mask_mc:Sprite;
      
      public var rc:Sprite;
      
      public var back_mc:Sprite;
      
      public function PanelBackground()
      {
         super();
      }
      
      override public function set width(param1:Number) : void
      {
         if(param1 > 1920)
         {
            this.back_mc.scaleX = param1 / 1920;
         }
         else if(this.back_mc.scaleX != 1)
         {
            this.back_mc.scaleX = 1;
         }
         this.mask_mc.width = param1 - 4 / MainScene.scaleFactor;
         this.rc.x = param1 - this.rc.width;
      }
   }
}

