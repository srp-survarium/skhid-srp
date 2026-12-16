package survarium.messages
{
   import flash.events.Event;
   import flash.external.ExternalInterface;
   import flash.text.TextField;
   import flash.text.TextFormat;
   import flash.text.TextFormatAlign;
   import scaleform.clik.events.ButtonEvent;

   public class MessageExit extends MessageAccept
   {
      public var background:McExitBackground = new McExitBackground();
      public var textField:TextField = MessagePaper.caption(343);

      public function MessageExit()
      {
         super();
         addChild(background);
         textField.defaultTextFormat = new TextFormat("Calibri",16,0xffffff,false,null,null,null,null,TextFormatAlign.CENTER);
         addChild(textField);
         btnAccept.x = 11;
         btnCancel.x = background.width - btnCancel.width - 11;
         btnAccept.y = btnCancel.y = background.height - btnAccept.height - 11;
         addChild(btnAccept);
         addChild(btnCancel);
      }

      override protected function configUI() : void
      {
         super.configUI();
         if(!_data) return;
         textField.text = _data.text;
         textField.y = Math.round((btnAccept.y - textField.height) / 2);
         if(_data.label_ok) btnAccept.label = _data.label_ok;
         if(_data.label_cancel) btnCancel.label = _data.label_cancel;
         addEventListener(Event.REMOVED_FROM_STAGE,onRemoved);
      }

      override protected function cleanUp(e:Event = null) : void
      {
         removeEventListener(Event.REMOVED_FROM_STAGE,onRemoved);
         super.cleanUp(e);
      }

      override protected function onMessageCancel(event:ButtonEvent = null) : void
      {
         removeEventListener(Event.REMOVED_FROM_STAGE,onRemoved);
         if(_data)
         {
            var callback:Function = _data.onNo as Function;
            _data.onNo = _data.onYes = null;
            if(callback != null) callback();
            ExternalInterface.call("cancel_changes",_data.selectedIndex);
         }
         super.onMessageCancel();
      }

      override protected function onMessageAccept(event:ButtonEvent = null) : void
      {
         removeEventListener(Event.REMOVED_FROM_STAGE,onRemoved);
         super.onMessageAccept();
         ExternalInterface.call("accept_changes",_data.selectedIndex);
         if(_data)
         {
            var callback:Function = _data.onYes as Function;
            _data.onNo = _data.onYes = null;
            if(callback != null) callback(_data);
         }
      }

      private function onRemoved(e:Event) : void
      {
         onMessageCancel();
      }
   }
}
