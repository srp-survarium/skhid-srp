package survarium.messages
{
   import scaleform.clik.controls.Button;
   import scaleform.clik.events.ButtonEvent;
   import survarium.data.LocalizationData;

   // Keep the buttons supplied by a specialised timeline. Plain confirmations
   // use the two original 0.21 buttons, with the current game's event names.
   public class MessageAccept extends MessageAcceptBase
   {
      public var btnAccept:Button;
      public var btnCancel:Button;
      public var btnClose:Button;

      public function MessageAccept()
      {
         super();
         if(!btnAccept) btnAccept = new SvButton1();
         if(!btnCancel) btnCancel = new SvButton2();
      }

      override protected function configUI() : void
      {
         btnAccept.label = LocalizationData.getName("ok");
         btnCancel.label = LocalizationData.getName("cancel");
         super.configUI();
         btnAccept.addEventListener(ButtonEvent.CLICK,onMessageAccept,false,0,true);
         btnCancel.addEventListener(ButtonEvent.CLICK,onMessageCancel,false,0,true);
         if(btnClose) btnClose.addEventListener(ButtonEvent.CLICK,onMessageCancel,false,0,true);
         tabEnabled = true;
      }
   }
}
