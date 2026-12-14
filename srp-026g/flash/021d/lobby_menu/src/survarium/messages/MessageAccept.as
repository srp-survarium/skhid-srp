package survarium.messages
{
   import flash.external.ExternalInterface;
   import flash.text.TextField;
   import scaleform.clik.constants.InputValue;
   import scaleform.clik.constants.NavigationCode;
   import scaleform.clik.controls.Button;
   import scaleform.clik.events.ButtonEvent;
   import scaleform.clik.events.InputEvent;
   import scaleform.clik.ui.InputDetails;
   import survarium.data.LocalizationData;
   
   public class MessageAccept extends SimpleMessage
   {
      
      public var yesBtn:Button;
      
      public var noBtn:Button;
      
      public function MessageAccept()
      {
         super();
         if(!this.yesBtn)
         {
            this.yesBtn = new SvButton1();
         }
         if(!this.noBtn)
         {
            this.noBtn = new SvButton2();
         }
         addEventListener(InputEvent.INPUT,this.handleInput,false,0,true);
         ExternalInterface.call("sound_play",13);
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
               break;
            case NavigationCode.ESCAPE:
               if(_loc2_.value == InputValue.KEY_UP)
               {
                  if(stage.focus is TextField)
                  {
                     stage.focus = this;
                  }
               }
               break;
            case NavigationCode.BACK:
               if(_loc2_.value == InputValue.KEY_UP)
               {
                  if(!stage.focus is TextField)
                  {
                     this.ohNo(null);
                     param1.handled = true;
                  }
               }
         }
      }
      
      public function close() : void
      {
         this.ohNo(null);
         removeEventListener(InputEvent.INPUT,this.handleInput);
      }
      
      override protected function configUI() : void
      {
         this.yesBtn.label = LocalizationData.getName("ok");
         this.noBtn.label = LocalizationData.getName("cancel");
         super.configUI();
         this.noBtn.addEventListener(ButtonEvent.CLICK,this.ohNo,false,0,true);
         this.yesBtn.addEventListener(ButtonEvent.CLICK,this.ohYes,false,0,true);
         tabEnabled = true;
      }
      
      protected function ohNo(param1:ButtonEvent) : void
      {
      }
      
      protected function ohYes(param1:ButtonEvent) : void
      {
      }
   }
}

