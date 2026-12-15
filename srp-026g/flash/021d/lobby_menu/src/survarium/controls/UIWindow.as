package survarium.controls
{
   import flash.events.Event;
   import scaleform.clik.controls.Button;
   import scaleform.clik.core.UIComponent;
   import scaleform.clik.events.ButtonEvent;
   import survarium.data.LocalizationData;
   
   public class UIWindow extends UIComponent
   {
      
      public var btn_close:Button;
      
      public var btn_close2:Button;
      
      public function UIWindow()
      {
         super();
         this.btn_close.addEventListener(ButtonEvent.CLICK,this.closeWindow);
         if(this.btn_close2)
         {
            LocalizationData.addButton(this.btn_close2,"close");
         }
         if(this.btn_close2)
         {
            this.btn_close2.addEventListener(ButtonEvent.CLICK,this.closeWindow);
         }
      }
      
      public function closeWindow(param1:Event = null) : void
      {
         MainScene.activeWindow = null;
         visible = false;
         dispatchEvent(new Event(Event.CLOSE));
      }
   }
}

