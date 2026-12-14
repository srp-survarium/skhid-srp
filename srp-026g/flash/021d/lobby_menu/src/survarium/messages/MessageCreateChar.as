package survarium.messages
{
   import flash.display.MovieClip;
   import flash.events.Event;
   import flash.external.ExternalInterface;
   import flash.filters.DropShadowFilter;
   import flash.text.TextField;
   import flash.text.TextFormat;
   import scaleform.clik.controls.TextInput;
   import scaleform.clik.events.ButtonEvent;
   import survarium.controls.Message;
   
   public class MessageCreateChar extends MessageApply
   {
      
      protected var textFieldMoney:TextField = new TextField();
      
      protected var textFieldAction:TextField = new TextField();
      
      protected var textInput:TextInput = new TextInputSkinnedChar();
      
      protected var coinIcon:MovieClip = new CoinsIcon2();
      
      public function MessageCreateChar()
      {
         super();
         background.width = 307;
         background.height = 180;
         addChild(background);
         var _loc1_:Array = [new DropShadowFilter(2,45,0,1,3,3)];
         var _loc2_:TextFormat = new TextFormat("Calibri",16,16777215);
         this.textInput.textField.filters = _loc1_;
         this.textFieldAction.x = 22;
         this.textFieldAction.y = 90;
         this.textFieldAction.width = 300;
         this.textFieldAction.height = 30;
         this.textFieldAction.selectable = false;
         this.textFieldAction.defaultTextFormat = _loc2_;
         this.textFieldAction.mouseEnabled = false;
         this.textFieldAction.filters = _loc1_;
         this.textFieldMoney.x = 245;
         this.textFieldMoney.y = this.textFieldAction.y;
         this.textFieldMoney.width = 100;
         this.textFieldMoney.defaultTextFormat = _loc2_;
         this.textFieldMoney.selectable = false;
         this.textFieldMoney.mouseEnabled = false;
         this.textFieldMoney.filters = _loc1_;
         textField.mouseEnabled = false;
         this.coinIcon.gotoAndStop(2);
         addChild(this.coinIcon);
         this.textInput.defaultText = "";
         this.textInput.maxChars = 31;
         this.textInput.textField.addEventListener(Event.CHANGE,this.onChange);
         this.textInput.x = 40;
         this.textInput.y = 50;
         this.textInput.setSize(230,this.textInput.height);
         this.textFieldMoney.x = 245;
         this.coinIcon.x = this.textFieldMoney.x - 35;
         this.coinIcon.y = this.textFieldMoney.y;
         yesBtn.x = 28;
         yesBtn.y = background.height - 40;
         addChild(yesBtn);
         noBtn.x = 196;
         noBtn.y = background.height - 40;
         addChild(noBtn);
         yesBtn.enabled = false;
         addChild(textField);
         addChild(this.textFieldMoney);
         addChild(this.textFieldAction);
         addChild(this.textInput);
      }
      
      protected function onChange(param1:Event) : void
      {
         yesBtn.enabled = this.textInput.textField.length > 0;
      }
      
      override protected function configUI() : void
      {
         var _loc1_:uint = 0;
         super.configUI();
         if(_data)
         {
            this.textFieldMoney.text = _data.createCost.toString();
            this.coinIcon.gotoAndStop(_data.createCostType + 1);
            textField.text = _data.text;
            this.textFieldAction.text = _data.stext;
            this.textInput.defaultText = _data.dtext;
            _loc1_ = this.textFieldAction.textWidth + this.coinIcon.width + this.textFieldMoney.textWidth + 15;
            this.textFieldAction.x = (background.width - _loc1_) / 2;
            this.coinIcon.x = this.textFieldAction.x + this.textFieldAction.textWidth + 13;
            this.textFieldMoney.x = this.coinIcon.x + this.coinIcon.width + 2;
         }
      }
      
      override protected function ohNo(param1:ButtonEvent) : void
      {
         if(_data)
         {
            if(_data.onNo is Function)
            {
               _data.onNo();
            }
            _data.onNo = null;
            _data.onYes = null;
         }
         removeEventListener(Event.REMOVED_FROM_STAGE,onRemoved);
         Message.onClick(_id,"no");
         ExternalInterface.call("cancel_changes",_data.selectedIndex);
         parent.removeChild(this);
      }
      
      override protected function ohYes(param1:ButtonEvent) : void
      {
         if(_data)
         {
            if(_data.onYes is Function)
            {
               _data.onYes(this.textInput.textField);
            }
            _data.onNo = null;
            _data.onYes = null;
         }
         removeEventListener(Event.REMOVED_FROM_STAGE,onRemoved);
         Message.onClick(_id,"yes",_data);
         ExternalInterface.call("accept_changes",_data.selectedIndex);
         parent.removeChild(this);
      }
   }
}

