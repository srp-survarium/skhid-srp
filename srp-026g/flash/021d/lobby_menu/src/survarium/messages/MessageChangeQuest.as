package survarium.messages
{
   import flash.external.ExternalInterface;
   import flash.text.TextField;
   import scaleform.clik.constants.InputValue;
   import scaleform.clik.constants.NavigationCode;
   import scaleform.clik.controls.Button;
   import scaleform.clik.controls.ScrollingListSmooth;
   import scaleform.clik.data.DataProvider;
   import scaleform.clik.events.ButtonEvent;
   import scaleform.clik.events.InputEvent;
   import scaleform.clik.events.ListEvent;
   import scaleform.clik.ui.InputDetails;
   import survarium.controls.Message;
   import survarium.data.LocalizationData;
   
   public class MessageChangeQuest extends SimpleMessage
   {
      
      public var list:ScrollingListSmooth;
      
      public var textFieldLabel:TextField;
      
      public var yesBtn:Button;
      
      public var noBtn:Button;
      
      public var textField:TextField;
      
      public function MessageChangeQuest()
      {
         super();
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
         var _loc1_:Array = null;
         LocalizationData.addButton(this.yesBtn,"change_quest");
         LocalizationData.addButton(this.noBtn,"cancel");
         super.configUI();
         this.noBtn.addEventListener(ButtonEvent.CLICK,this.ohNo,false,0,true);
         this.yesBtn.addEventListener(ButtonEvent.CLICK,this.ohYes,false,0,true);
         tabEnabled = true;
         this.yesBtn.enabled = false;
         if(_data)
         {
            _loc1_ = _data.proposals as Array;
            this.list.dataProvider = new DataProvider(_loc1_);
            this.list.addEventListener(ListEvent.INDEX_CHANGE,this.onListIndexChange);
         }
         this.textField.text = LocalizationData.getName("quest_change_warning");
         this.textFieldLabel.text = LocalizationData.getName("quest_change_label");
      }
      
      private function onListIndexChange(param1:ListEvent) : void
      {
         trace("MCQ::onListIndexChange",this.list.selectedIndex);
         if(this.list.selectedIndex != -1)
         {
            this.yesBtn.enabled = true;
         }
         else
         {
            this.yesBtn.enabled = false;
         }
      }
      
      protected function ohNo(param1:ButtonEvent) : void
      {
         Message.onClick(_id,"no");
         parent.removeChild(this);
      }
      
      protected function ohYes(param1:ButtonEvent) : void
      {
         var _loc2_:Function = null;
         if(!this.yesBtn.enabled)
         {
            return;
         }
         Message.onClick(_id,"yes",_data);
         ExternalInterface.call("accept_change_quest",uint(this.list.dataProvider[this.list.selectedIndex].id),uint(_data.callerId));
         parent.removeChild(this);
         if(_data)
         {
            _loc2_ = _data.onYes as Function;
            _data.onNo = null;
            _data.onYes = null;
            if(_loc2_ is Function)
            {
               _loc2_(_data);
            }
         }
      }
   }
}

