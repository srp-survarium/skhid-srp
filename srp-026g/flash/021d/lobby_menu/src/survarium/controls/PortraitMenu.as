package survarium.controls
{
   import flash.display.Sprite;
   import flash.events.Event;
   import flash.events.MouseEvent;

   // Keep the native portrait mask and the rename pencil's own hit area.
   public class PortraitMenu extends Sprite
   {
      public function PortraitMenu(panel:StatusPanel)
      {
         super();
         name = "portrait";
         x = 62;
         y = 9;
         mouseChildren = false;
         buttonMode = true;
         // Scaleform skips zero-alpha fills when hit testing.
         graphics.beginFill(0,0.01);
         graphics.drawRect(0,0,77,77);
         graphics.endFill();
         addEventListener(MouseEvent.CLICK,function(e:MouseEvent):void
         {
            panel.dispatchEvent(new Event(StatusPanel.LOBBY_WINDOW));
         });
      }
   }
}
