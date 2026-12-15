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
      
      override public function handleInput(event:InputEvent) : void
      {
         if(event.isDefaultPrevented())
         {
            return;
         }
         var details:InputDetails = event.details;
         var index:uint = details.controllerIndex;
         switch(details.navEquivalent)
         {
            case NavigationCode.ENTER:
               if(details.value == InputValue.KEY_UP)
               {
                  this.ohYes(null);
                  event.handled = true;
               }
               break;
            case NavigationCode.ESCAPE:
               if(details.value == InputValue.KEY_UP)
               {
                  if(stage.focus is TextField)
                  {
                     stage.focus = this;
                  }
               }
               break;
            case NavigationCode.BACK:
               if(details.value == InputValue.KEY_UP)
               {
                  if(!stage.focus is TextField)
                  {
                     this.ohNo(null);
                     event.handled = true;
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
      
      protected function ohNo(event:ButtonEvent) : void
      {
      }
      
      protected function ohYes(event:ButtonEvent) : void
      {
      }
   }
}

