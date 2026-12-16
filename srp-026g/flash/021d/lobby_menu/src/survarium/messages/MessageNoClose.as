package survarium.messages
{
   import flash.events.Event;
   import flash.events.MouseEvent;
   import flash.text.TextField;
   import flash.text.TextFieldAutoSize;

   public class MessageNoClose extends MessageBase
   {
      private static const WIDTH:int = 283;
      public var _message:TextField = MessagePaper.caption(WIDTH);
      public var _body:MessagePaper = new MessagePaper();

      public function MessageNoClose()
      {
         super();
         addChild(_body);
         addChild(_message);
         _body.addEventListener(MouseEvent.MOUSE_DOWN,beginDrag);
         addEventListener(MouseEvent.MOUSE_UP,endDrag);
      }

      override protected function cleanUp(e:Event = null) : void
      {
         _body.removeEventListener(MouseEvent.MOUSE_DOWN,beginDrag);
         removeEventListener(MouseEvent.MOUSE_UP,endDrag);
         super.cleanUp(e);
      }

      public function set text(value:String) : void
      {
         _message.autoSize = TextFieldAutoSize.LEFT;
         _message.text = value;
         if(_message.height > 400)
         {
            _message.autoSize = TextFieldAutoSize.NONE;
            _message.height = 400;
         }
         resize();
      }

      public function get text() : String
      {
         return _message.text;
      }

      protected function resize() : void
      {
         _body.fit(WIDTH,Math.max(_message.height + 40,80));
      }

      private function beginDrag(e:MouseEvent) : void
      {
         if(parent) parent.addChild(this);
         startDrag();
      }

      private function endDrag(e:MouseEvent) : void
      {
         stopDrag();
      }
   }
}
