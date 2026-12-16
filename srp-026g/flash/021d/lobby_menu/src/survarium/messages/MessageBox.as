package survarium.messages
{
   import flash.events.Event;
   import flash.external.ExternalInterface;
   import flash.ui.Keyboard;
   import scaleform.clik.constants.InputValue;
   import scaleform.clik.controls.Button;
   import scaleform.clik.events.ButtonEvent;
   import scaleform.clik.events.InputEvent;
   import survarium.controls.Message;

   public class MessageBox extends MessageNoClose
   {
      public var _enter:Button = new SvButton2();

      public function MessageBox()
      {
         super();
         addChild(_enter);
         _enter.label = "OK";
         _enter.addEventListener(ButtonEvent.CLICK,close);
         addEventListener(InputEvent.INPUT,handleInput,false,0,true);
         tabChildren = false;
         focusable = true;
      }

      override protected function cleanUp(e:Event = null) : void
      {
         _enter.removeEventListener(ButtonEvent.CLICK,close);
         removeEventListener(InputEvent.INPUT,handleInput);
         super.cleanUp(e);
      }

      override protected function resize() : void
      {
         _enter.y = Math.round(_message.height + 64);
         _body.fit(283,_enter.y + _enter.height + 23);
         _enter.x = Math.round((_body.width - _enter.width) / 2);
      }

      protected function close(e:Event = null) : void
      {
         Message.close(_id);
         ExternalInterface.call("system_message_ok_clicked",_id);
      }

      override public function cancelByEsc() : void
      {
         close();
      }

      override public function handleInput(event:InputEvent) : void
      {
         if(!event.isDefaultPrevented() && event.details.code == Keyboard.ENTER &&
            event.details.value == InputValue.KEY_UP)
         {
            close();
            event.handled = true;
         }
      }
   }
}
