package survarium.messages
{
   import flash.display.MovieClip;
   import flash.display.Sprite;
   import flash.external.ExternalInterface;
   import flash.filters.DropShadowFilter;
   import flash.text.TextField;
   import flash.text.TextFieldAutoSize;
   import flash.text.TextFormat;
   import flash.text.TextFormatAlign;
   import scaleform.clik.controls.Button;
   import scaleform.clik.events.ButtonEvent;
   import scaleform.clik.events.IndexEvent;
   import survarium.controls.InventoryList;
   import survarium.controls.Message;
   import survarium.controls.NumericStepperSrv;
   import survarium.controls.PlayerInfo;
   import survarium.controls.PlayerProfile;
   import survarium.data.LocalizationData;
   
   public class MessageAsk extends MessageAccept
   {
      
      protected var _money_type:Boolean = false;
      
      protected var _step:uint = 1;
      
      protected var _price:Number = 1;
      
      public var btn_close:Button = new ButtonCloseWindow2();
      
      public var slider:NumericStepperSrv = new OptionStepperBtn();
      
      public var _windowLabel:TextField = new TextField();
      
      public var _ItemLabel:TextField = new TextField();
      
      public var _CountLabel:TextField = new TextField();
      
      public var _CountPrice:TextField = new TextField();
      
      public var _priceLabel:TextField = new TextField();
      
      public var content:Sprite = new Sprite();
      
      public var _goldIcon:MovieClip = new CoinsIcon2();
      
      public var item_back:MovieClip = new InventoryItemBack();
      
      public var _CountLabel2:TextField = new TextField();
      
      public var background:MovieClip = new MessageSmallBackground();
      
      public function MessageAsk()
      {
         super();
         addChild(this.background);
         this.background.width += 35;
         this.background.height += 16;
         this.item_back.x = 2;
         this.item_back.y = 25;
         this.btn_close.x = this.background.width - this.btn_close.width - 5;
         this.btn_close.y = 3;
         addChild(this.btn_close);
         this.slider.x = 48;
         this.slider.y = 147;
         addChild(this.content);
         this.slider.editable = true;
         var _loc1_:Array = [new DropShadowFilter(2,45,0,1,3,3)];
         var _loc2_:TextFormat = new TextFormat("Calibri",16,16777215,true);
         var _loc3_:TextFormat = new TextFormat("Calibri",20,16777215,true);
         var _loc4_:int = 9;
         this._ItemLabel.x = _loc4_;
         this._ItemLabel.y = 43;
         this._ItemLabel.autoSize = TextFieldAutoSize.LEFT;
         this._ItemLabel.defaultTextFormat = _loc2_;
         this._ItemLabel.filters = _loc1_;
         this._ItemLabel.selectable = false;
         addChild(this._ItemLabel);
         this._goldIcon.scaleX = this._goldIcon.scaleY = 0.7;
         this._windowLabel.x = _loc4_;
         this._windowLabel.y = 8;
         this._windowLabel.autoSize = TextFieldAutoSize.LEFT;
         this._windowLabel.defaultTextFormat = _loc3_;
         this._windowLabel.filters = _loc1_;
         this._windowLabel.selectable = false;
         addChild(this._windowLabel);
         var _loc5_:TextFormat = new TextFormat("Calibri",11,16777215,true);
         this._priceLabel.x = 136;
         this._priceLabel.y = 108;
         this._priceLabel.width = 70;
         this._priceLabel.height = 18;
         this._priceLabel.defaultTextFormat = _loc5_;
         this._priceLabel.filters = _loc1_;
         this._priceLabel.selectable = false;
         _loc5_ = new TextFormat("Calibri",21,16777215,true);
         _loc5_.align = TextFormatAlign.LEFT;
         this._CountPrice.x = this.slider.x + 110;
         this._CountPrice.y = this.slider.y - 0;
         this._CountPrice.width = 70;
         this._CountPrice.height = 24;
         this._CountPrice.defaultTextFormat = _loc5_;
         this._CountPrice.filters = _loc1_;
         this._CountPrice.selectable = false;
         addChild(this._CountPrice);
         _loc5_ = new TextFormat("Calibri",16,16777215);
         this._CountLabel.x = 67;
         this._CountLabel.y = 31;
         this._CountLabel.width = 108;
         this._CountLabel.height = 24;
         this._CountLabel.defaultTextFormat = _loc5_;
         this._CountLabel.filters = _loc1_;
         this._CountLabel.selectable = false;
         _loc5_ = new TextFormat("Calibri",11,16777215);
         this._CountLabel2.x = 67;
         this._CountLabel2.y = 153;
         this._CountLabel2.width = 108;
         this._CountLabel2.height = 18;
         this._CountLabel2.defaultTextFormat = _loc5_;
         this._CountLabel2.filters = _loc1_;
         this._CountLabel2.selectable = false;
         addChild(this._CountLabel2);
         this._goldIcon.x = this._CountPrice.x - this._goldIcon.width - 5;
         this._goldIcon.y = this._CountPrice.y + 8;
         addChild(this._goldIcon);
         addChild(this.slider);
         yesBtn.x = _loc4_;
         yesBtn.y = this.background.height - yesBtn.height - _loc4_;
         addChild(yesBtn);
         noBtn.x = this.background.width - noBtn.width - _loc4_;
         noBtn.y = yesBtn.y;
         addChild(noBtn);
         this.content.x = 35;
         this.content.y = 62;
      }
      
      public function hideSlider() : void
      {
         this.slider.visible = false;
         this._CountLabel.visible = false;
      }
      
      protected function setSliderProp(param1:Number = 100, param2:uint = 1, param3:uint = 0) : void
      {
         if(!param3 || param3 > param1)
         {
            param3 = param2;
         }
         trace("setSliderProp:",param1,param2,param3);
         this.slider.maximum = param1;
         this.slider.minimum = param2 > param1 ? param1 : param2;
         this.slider.stepSize = param2;
         this.slider.value = param3;
         this.onSliderUpdate();
      }
      
      protected function onSliderUpdate(param1:IndexEvent = null) : void
      {
         var _loc2_:int = this.slider.value;
         var _loc3_:int = _loc2_ / this._step * this._price;
         trace("onSliderUpdate::",_loc3_);
         trace("ammount::",_loc2_,this._step,this._price);
         this._CountPrice.text = String(_loc3_);
         if(this._step > 1)
         {
            this._CountLabel.text = "x" + this._step.toString();
         }
         else
         {
            this._CountLabel.text = LocalizationData.getName("item_piece_postfix");
         }
         this._CountLabel.visible = false;
         if(_loc2_ == 0)
         {
            yesBtn.enabled = false;
         }
         else
         {
            yesBtn.enabled = true;
         }
      }
      
      protected function updateSlider(param1:ButtonEvent) : void
      {
         var _loc2_:uint = 0;
         if(param1.target.name == "btnMax")
         {
            _loc2_ = this.slider.maximum;
         }
         this.slider.value = _loc2_;
         this.slider.validateNow();
      }
      
      override protected function configUI() : void
      {
         var _loc3_:Sprite = null;
         super.configUI();
         LocalizationData.addButton(yesBtn,"accept");
         LocalizationData.addTextField(this._windowLabel,"buy");
         this.slider.addEventListener(IndexEvent.INDEX_CHANGE,this.onSliderUpdate);
         this.btn_close.addEventListener(ButtonEvent.CLICK,this.ohNo,false,0,true);
         this._CountLabel.visible = false;
         if(_data)
         {
            if(_data.clip_size)
            {
               this._price = _data.price;
            }
            else
            {
               this._price = _data.price;
            }
            if(_data.count > 1 || Boolean(_data.is_stack))
            {
               this.update_slider();
               this.background.gotoAndStop(1);
            }
            else
            {
               this.hideSlider();
               this._priceLabel.visible = false;
            }
            this._ItemLabel.text = _data.name;
            if(_data.icon)
            {
               _loc3_ = _data.icon;
               _loc3_.x = Math.max(0,(186 - _loc3_.width) / 2);
               this.content.addChild(_loc3_);
            }
         }
         if(Boolean(_data) && Boolean(_data.sellers) && (_data.sellers as Array).length == 1)
         {
            this.item_back.gotoAndStop(_data.sellers[0].faction_id + 1);
         }
         else
         {
            this.item_back.gotoAndStop(1);
         }
         trace("configMA::",_data.price,this._step);
         var _loc1_:int = this.slider.value;
         this._priceLabel.text = String(_data.price);
         var _loc2_:int = _loc1_ / this._step * this._price;
         trace("ammount::",_loc1_,this._step,this._price);
         if(this.slider.visible)
         {
            this._CountPrice.text = String(_loc2_);
         }
         else
         {
            this._CountPrice.text = String(int(this._price));
            this._CountPrice.x = (this.background.width - this._CountPrice.textWidth) / 2;
            this._goldIcon.x = this._CountPrice.x - this._goldIcon.width - 2;
         }
         this._goldIcon.visible = !this.slider.visible;
         if(_data.price != undefined && _data.sell == undefined)
         {
            if(this.slider.visible)
            {
               yesBtn.enabled = PlayerInfo.genericMoney >= _loc2_ && _loc1_ != 0;
            }
            else
            {
               yesBtn.enabled = PlayerInfo.genericMoney >= 1 * this._price;
            }
         }
      }
      
      protected function update_slider() : void
      {
         var _loc1_:Number = NaN;
         var _loc2_:uint = 0;
         var _loc3_:Number = NaN;
         if(_data.clip_size)
         {
            this._step = _data.clip_size;
         }
         if(!this._money_type)
         {
            _loc2_ = PlayerInfo.genericMoney;
         }
         else
         {
            _loc2_ = PlayerInfo.premiumMoney;
         }
         if(_data.price != undefined && _data.sell == undefined)
         {
            _loc3_ = this._price < 1 ? Math.min(Math.max(0,int(int(InventoryList.MAX_FREE_ITEMS_COUNT - _data.currentCount) / this._step) * this._step),100 * this._step) : int(int(_loc2_ / this._price) / this._step) * this._step;
         }
         else
         {
            _loc3_ = Math.ceil(_data.count / this._step) * this._step;
         }
         trace("race1::",this._price,_data.price,_loc3_,_data.count,this._step,_data.sell,PlayerProfile.getPocketSize(),_data.quick_slot_item_size);
         if(Boolean(_data.targetSlot) && _data.targetSlot != 100)
         {
            if(_data.targetSlot < 100)
            {
               _loc1_ = Math.min(100 * this._step,_loc3_,int(PlayerProfile.getPocketSize() / _data.quick_slot_item_size));
            }
            else if(!_data.originData)
            {
               _loc1_ = Math.min(100 * this._step,_loc3_,int((PlayerProfile.getWeightMax() - PlayerProfile.getWeightCurrent()) / _data.weight));
            }
            else
            {
               _loc1_ = Math.min(100 * this._step,_loc3_,int((PlayerProfile.getWeightMax() - PlayerProfile.getWeightCurrent() + _data.originData.weight * _data.originData.condition_or_stack) / _data.weight));
            }
         }
         else
         {
            _loc1_ = Math.min(_loc3_,100 * this._step);
         }
         _loc1_ = Math.max(0,_loc1_);
         trace("CreateAskSellWindow::",_loc1_,_loc3_,_data.originData,_data.targetSlot,this._step,_data.currentCount,this._price);
         if(_data.sell != undefined)
         {
            this.setSliderProp(Math.min(_loc1_,_data.count != undefined ? Number(_data.count) : _loc1_),this._step);
         }
         else if(!_data.originData)
         {
            this.setSliderProp(_loc1_,this._step);
         }
         else
         {
            this.setSliderProp(_loc1_,this._step,_data.originData.condition_or_stack);
         }
         var _loc4_:int = this.slider.value;
         var _loc5_:int = _loc4_ / this._step * this._price;
         trace("ammount::",_loc4_,this._step,this._price);
         if(this.slider.visible)
         {
            this._CountPrice.text = String(_loc5_);
         }
         else
         {
            this._CountPrice.text = String(this._price);
         }
         if(_data.price != undefined && _data.sell == undefined)
         {
            if(this.slider.visible)
            {
               yesBtn.enabled = PlayerInfo.genericMoney >= _loc5_ && _loc4_ != 0;
            }
            else
            {
               yesBtn.enabled = PlayerInfo.genericMoney >= 1 * this._price;
            }
         }
      }
      
      protected function changeMoneyType(param1:ButtonEvent = null) : void
      {
         this._money_type = !this._money_type;
         this.update_slider();
      }
      
      override protected function ohNo(param1:ButtonEvent) : void
      {
         Message.onClick(_id,"no");
         parent.removeChild(this);
         this.content.removeChild(this.content.getChildAt(0));
      }
      
      override protected function ohYes(param1:ButtonEvent) : void
      {
         if(this.slider.visible)
         {
            _data.count = uint(uint(this.slider.value / this._step));
         }
         else
         {
            _data.count = uint(1);
         }
         Message.onClick(_id,"yes",_data);
         trace("buy_ok_clicked",_data.uid,_data.count,_data.seller,_data.targetSlot);
         if(_data.targetSlot == 100)
         {
            ExternalInterface.call("buy_ok_clicked",_data.uid,uint(_data.count),uint(_data.seller),this._money_type);
         }
         parent.removeChild(this);
         this.content.removeChild(this.content.getChildAt(0));
         if(_data.onYes)
         {
            _data.onYes(_data);
            _data.onYes = null;
            _data.icon = null;
         }
      }
   }
}

