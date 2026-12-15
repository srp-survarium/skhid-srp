package survarium.messages
{
   import flash.events.Event;
   import flash.events.MouseEvent;
   import flash.text.TextFieldAutoSize;
   import scaleform.clik.constants.InputValue;
   import scaleform.clik.constants.NavigationCode;
   import scaleform.clik.controls.Button;
   import scaleform.clik.events.ButtonEvent;
   import scaleform.clik.events.InputEvent;
   import scaleform.clik.ui.InputDetails;
   
   public class MessageBox extends MessageNoClose
   {
      
      public var _enter:Button = new SvButton2();
      
      public function MessageBox()
      {
         super();
         addChild(this._enter);
         this._enter.label = "OK";
         this._enter.addEventListener(ButtonEvent.CLICK,this.close);
         trace("addInput");
         addEventListener(InputEvent.INPUT,this.handleInput,false,0,true);
         tabChildren = false;
         focusable = true;
      }
      
      override public function close(param1:Event = null) : void
      {
         super.close(param1);
         this._enter.removeEventListener(MouseEvent.MOUSE_DOWN,this.close);
         trace("removeInput");
         removeEventListener(InputEvent.INPUT,this.handleInput);
      }
      
      override public function handleInput(param1:InputEvent) : void
      {
         trace("MB::handleInput::",param1.isDefaultPrevented());
         if(param1.isDefaultPrevented())
         {
            return;
         }
         var _loc2_:InputDetails = param1.details;
         switch(_loc2_.navEquivalent)
         {
            case NavigationCode.ENTER:
               if(_loc2_.value == InputValue.KEY_UP)
               {
                  this.close();
                  param1.handled = true;
               }
               break;
            case NavigationCode.ESCAPE:
               if(_loc2_.value == InputValue.KEY_UP)
               {
                  this.close();
                  param1.handled = true;
               }
         }
      }
      
      override protected function resize() : void
      {
         if(_message.height > 400)
         {
            _message.autoSize = TextFieldAutoSize.NONE;
            _message.height = 400;
         }
         else
         {
            _message.autoSize = TextFieldAutoSize.LEFT;
         }
         var _loc1_:uint = 23;
         _body.height = Math.max(_message.height + textOffset * 2 + this._enter.height + _loc1_,80);
         updatePattern();
         this._enter.x = (_body.width - this._enter.width) / 2;
         this._enter.y = _body.height - this._enter.height - _loc1_;
      }
   }
}

