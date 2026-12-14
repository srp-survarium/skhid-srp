package survarium.messages
{
   import flash.display.MovieClip;
   import flash.display.Sprite;
   import flash.external.ExternalInterface;
   import flash.text.TextField;
   import scaleform.clik.constants.InputValue;
   import scaleform.clik.constants.NavigationCode;
   import scaleform.clik.controls.Button;
   import scaleform.clik.controls.ButtonBar;
   import scaleform.clik.data.DataProvider;
   import scaleform.clik.events.ButtonEvent;
   import scaleform.clik.events.IndexEvent;
   import scaleform.clik.events.InputEvent;
   import scaleform.clik.ui.InputDetails;
   import survarium.controls.Message;
   import survarium.controls.PlayerInfo;
   import survarium.data.LocalizationData;
   
   public class MessagePremium extends SimpleMessage
   {
      
      public var list:ButtonBar;
      
      public var background:Sprite;
      
      public var yesBtn:Button;
      
      public var buyBtn:Button;
      
      public var noBtn:Button;
      
      public var textFieldPremium:TextField;
      
      public var textFieldBonus:TextField;
      
      public var textFieldValue:TextField;
      
      public var coin:MovieClip;
      
      public var btnAddPremumMoney:Button;
      
      protected const LIST_OFFSET_TOP:uint = 97;
      
      protected const LIST_OFFSET_BOTTOM:uint = 82;
      
      public function MessagePremium()
      {
         super();
         addEventListener(InputEvent.INPUT,this.handleInput,false,0,true);
         this.coin.gotoAndStop(2);
      }
      
      override public function handleInput(param1:InputEvent) : void
      {
         trace("MP::handleInput",param1.isDefaultPrevented(),param1.target,param1.currentTarget,param1.handled);
         var _loc2_:InputDetails = param1.details;
         var _loc3_:uint = _loc2_.controllerIndex;
         switch(_loc2_.navEquivalent)
         {
            case NavigationCode.ENTER:
               if(_loc2_.value == InputValue.KEY_UP)
               {
                  trace("YES!!");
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
         var _loc1_:int = 0;
         var _loc2_:Array = null;
         var _loc3_:uint = 0;
         var _loc4_:int = 0;
         var _loc5_:int = 0;
         var _loc6_:Boolean = false;
         LocalizationData.addButton(this.yesBtn,"buy");
         LocalizationData.addButton(this.noBtn,"cancel");
         this.textFieldBonus.defaultTextFormat = this.textFieldBonus.getTextFormat();
         this.textFieldPremium.defaultTextFormat = this.textFieldPremium.getTextFormat();
         this.textFieldBonus.text = LocalizationData.getName("premium_bonus");
         this.textFieldPremium.text = LocalizationData.getName("premium");
         this.textFieldBonus.mouseEnabled = this.textFieldPremium.mouseEnabled = false;
         this.textFieldValue.mouseEnabled = false;
         super.configUI();
         this.noBtn.addEventListener(ButtonEvent.CLICK,this.ohNo,false,0,true);
         this.yesBtn.addEventListener(ButtonEvent.CLICK,this.ohYes,false,0,true);
         tabEnabled = true;
         this.yesBtn.enabled = false;
         this.textFieldValue.text = "0";
         if(_data)
         {
            _loc1_ = -1;
            _loc2_ = _data.options;
            _loc3_ = 0;
            while(_loc3_ < _loc2_.length)
            {
               _loc6_ = PlayerInfo.premiumMoney >= _loc2_[_loc3_].value;
               _loc2_[_loc3_].enabled = _loc6_;
               if(_loc6_ && _loc1_ == -1)
               {
                  _loc1_ = int(_loc3_);
               }
               _loc3_++;
            }
            _loc4_ = height / scaleY - (this.LIST_OFFSET_TOP + this.LIST_OFFSET_BOTTOM);
            _loc5_ = _loc2_.length * 32;
            this.list.height = _loc5_ + 5;
            this.list.y = (_loc4_ - _loc5_) / 2 + this.LIST_OFFSET_TOP;
            this.yesBtn.x = int(this.yesBtn.x + 1);
            this.list.addEventListener(IndexEvent.INDEX_CHANGE,this.onPremiumSelected);
            this.list.dataProvider = new DataProvider(_loc2_);
            this.list.selectedIndex = _loc1_;
            if(_loc1_ != -1)
            {
               this.textFieldValue.text = _loc2_[_loc1_].value;
               this.yesBtn.enabled = true;
            }
         }
         stage.focus = this.list;
      }
      
      private function onPremiumSelected(param1:IndexEvent) : void
      {
         var _loc2_:Button = this.list.getButtonAt(this.list.selectedIndex);
         if(!_loc2_ || !_loc2_.data || this.list.selectedIndex == -1)
         {
            return;
         }
         this.textFieldValue.text = _loc2_.data.value;
         if(_loc2_.enabled)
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
         ExternalInterface.call("accept_premium",this.list.dataProvider[this.list.selectedIndex].id);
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

