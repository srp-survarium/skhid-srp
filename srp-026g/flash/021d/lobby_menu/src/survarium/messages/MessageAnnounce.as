package survarium.messages
{
   import flash.events.MouseEvent;
   import flash.external.ExternalInterface;
   import flash.text.TextField;
   import flash.text.TextFieldAutoSize;
   import scaleform.clik.constants.ConstrainMode;
   import scaleform.clik.constants.InputValue;
   import scaleform.clik.constants.InvalidationType;
   import scaleform.clik.constants.NavigationCode;
   import scaleform.clik.events.InputEvent;
   import scaleform.clik.ui.InputDetails;
   import scaleform.clik.utils.Constraints;
   import survarium.controls.Message;
   import survarium.data.LocalizationData;
   
   public class MessageAnnounce extends SimpleMessage
   {
      
      protected static var _in:int = 0;
      
      public var textField:TextField;
      
      public var yesBtn:*;
      
      protected var _ids:int;
      
      public function MessageAnnounce()
      {
         super();
         ++_in;
         this._ids = _in;
         addEventListener(InputEvent.INPUT,this.handleInput,false,0,true);
      }
      
      override public function handleInput(param1:InputEvent) : void
      {
         if(param1.isDefaultPrevented())
         {
            return;
         }
         var _loc2_:InputDetails = param1.details;
         var _loc3_:uint = _loc2_.controllerIndex;
         switch(_loc2_.navEquivalent)
         {
            case NavigationCode.ENTER:
               if(_loc2_.value == InputValue.KEY_UP)
               {
                  this.ohYes(null);
                  param1.handled = true;
               }
         }
      }
      
      override protected function configUI() : void
      {
         super.configUI();
         constraints = new Constraints(this,ConstrainMode.COUNTER_SCALE);
         constraints.addElement("textField",this.textField,Constraints.ALL);
         constraints.addElement("yesBtn",this.yesBtn,Constraints.RIGHT | Constraints.BOTTOM);
         this.textField.autoSize = TextFieldAutoSize.LEFT;
         this.textField.wordWrap = false;
         this.yesBtn.addEventListener(MouseEvent.CLICK,this.ohYes,false,0,true);
         LocalizationData.addButton(this.yesBtn,"ok");
         tabEnabled = true;
      }
      
      override protected function draw() : void
      {
         if(isInvalid(InvalidationType.DATA))
         {
            if(_data)
            {
               this.textField.text = _data.text;
            }
         }
      }
      
      protected function ohYes(param1:MouseEvent) : void
      {
         Message.onClick(_id,"yes",_data);
         ExternalInterface.call("announce_ok_clicked");
         parent.removeChild(this);
      }
   }
}

