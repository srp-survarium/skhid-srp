package survarium.messages
{
   import flash.external.ExternalInterface;
   import flash.text.TextField;
   import scaleform.clik.controls.Button;
   import scaleform.clik.events.ButtonEvent;
   import survarium.controls.Message;
   import survarium.data.LocalizationData;
   
   public class MessageAskInvite extends MessageAccept
   {
      
      public var textFieldName:TextField;
      
      public var textField:TextField;
      
      public var btnHide:Button;
      
      protected var message_id:uint;
      
      protected var message_type:uint;
      
      public function MessageAskInvite()
      {
         super();
      }
      
      override public function setMessageData(param1:int, param2:Object) : void
      {
         super.setMessageData(param1,param2);
         if(!param2)
         {
            return;
         }
         this.message_id = param2.id;
         this.message_type = param2.type;
         this.textFieldName.text = param2.name;
         this.textField.text = param2.text;
         this.btnHide.addEventListener(ButtonEvent.CLICK,this.hideMe);
         yesBtn.enabled = param2.acceptable;
      }
      
      private function hideMe(param1:ButtonEvent) : void
      {
         parent.removeChild(this);
         super.ohNo(param1);
         Message.onClick(_id);
      }
      
      override protected function configUI() : void
      {
         super.configUI();
         LocalizationData.addButton(yesBtn,"confirm");
         LocalizationData.addButton(noBtn,"cancel");
      }
      
      override protected function ohNo(param1:ButtonEvent) : void
      {
         parent.removeChild(this);
         trace("MessageAskInvite::read",1);
         ExternalInterface.call("important_message_read",this.message_id,uint(1),this.message_type);
         super.ohNo(param1);
         Message.onClick(_id);
      }
      
      override protected function ohYes(param1:ButtonEvent) : void
      {
         parent.removeChild(this);
         trace("MessageAskInvite::read",0);
         ExternalInterface.call("important_message_read",this.message_id,uint(0),this.message_type);
         super.ohYes(param1);
         Message.onClick(_id);
      }
   }
}

