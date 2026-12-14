package survarium.controls
{
   import flash.display.MovieClip;
   import flash.events.Event;
   import flash.external.ExternalInterface;
   import flash.text.TextField;
   import scaleform.clik.controls.Button;
   import scaleform.clik.controls.ScrollBar;
   import scaleform.clik.controls.TileListSmoothR;
   import scaleform.clik.data.DataProvider;
   import scaleform.clik.events.ButtonEvent;
   import scaleform.clik.events.ListEvent;
   import survarium.data.LocalizationData;
   
   public class ProfilesList extends MovieClip
   {
      
      public var btnCreateChar:Button;
      
      public var itemsTileList:TileListSmoothR;
      
      public var scroller:ScrollBar;
      
      public var btnLock:Button;
      
      public var textFieldCreateChar:TextField;
      
      public var textfieldPrice:TextField;
      
      public var icon_money:MovieClip;
      
      protected var tx:TextField = new TextField();
      
      protected var _add_profile_button_text:String = "enabled";
      
      protected var _add_profile_button_blocked_text:String = "disabled";
      
      protected var _profiles:Array;
      
      protected var _profileCost:uint = 0;
      
      protected var _profileMoneyType:uint = 0;
      
      public function ProfilesList()
      {
         super();
         this.btnCreateChar.tooltipRendererName = "SrvProfileTipRenderer";
         this.btnLock.mouseEnabled = false;
         this.btnLock.enabled = false;
         LocalizationData.addTextField(this.textFieldCreateChar,"button_buy_profile_text");
         LocalizationData.addCallback(this.onLocal,"button_buy_profile_text");
         LocalizationData.addButton(this.btnLock,"change_profile");
         this.textFieldCreateChar.mouseEnabled = false;
         this.textfieldPrice.mouseEnabled = false;
         this.icon_money.mouseEnabled = false;
         this.icon_money.gotoAndStop(2);
         this.btnCreateChar.addEventListener(ButtonEvent.CLICK,this.createProfileClick);
         this.itemsTileList.addEventListener(ListEvent.INDEX_CHANGE,this.onProfileSelected);
         this.btnLock.addEventListener(ButtonEvent.CLICK,this.onArrowClick);
         this.setCreateEnabled(false);
      }
      
      public function setProfileCost(param1:uint, param2:uint) : void
      {
         this._profileCost = param1;
         this._profileMoneyType = param2;
      }
      
      public function selectProfile(param1:uint) : void
      {
         trace("PL:selectProfile",param1,this.itemsTileList.selectedIndex);
         this.itemsTileList.removeEventListener(ListEvent.INDEX_CHANGE,this.onProfileSelected);
         if(this.itemsTileList.selectedIndex != param1)
         {
            this.itemsTileList.selectedIndex = param1;
            this.itemsTileList.validateNow();
         }
         else if(this.itemsTileList.selectedIndex != -1)
         {
         }
         this.itemsTileList.addEventListener(ListEvent.INDEX_CHANGE,this.onProfileSelected);
         trace("PL:selectProfile:End");
      }
      
      public function setupProfiles(param1:Array) : void
      {
         this._profiles = param1;
         this.itemsTileList.removeEventListener(ListEvent.INDEX_CHANGE,this.onProfileSelected);
         this.itemsTileList.dataProvider = new DataProvider(param1);
         var _loc2_:int = Math.min(param1.length,7) * this.itemsTileList.rowHeight;
         this.itemsTileList.height = _loc2_;
         this.itemsTileList.y = 448 - _loc2_;
         this.scroller.y = this.itemsTileList.y;
         this.scroller.height = this.btnCreateChar.y + this.btnCreateChar.height - this.scroller.y;
         this.itemsTileList.validateNow();
         this.itemsTileList.addEventListener(ListEvent.INDEX_CHANGE,this.onProfileSelected);
      }
      
      public function updateProfile(param1:uint, param2:uint, param3:uint) : void
      {
         this._profiles[param1].experience_current = param2;
         this._profiles[param1].experience_next_level = param3;
         this.itemsTileList.dataProvider.invalidate();
         this.scroller.y = this.itemsTileList.y;
         this.scroller.height = this.btnCreateChar.y + this.btnCreateChar.height - this.scroller.y;
      }
      
      public function hideMe() : void
      {
         if(y > -547 + 22)
         {
            this.btnLock.scaleY = 1;
            removeEventListener(Event.ENTER_FRAME,this.showmove);
            addEventListener(Event.ENTER_FRAME,this.hidemove);
         }
      }
      
      public function showMe() : void
      {
         this.textfieldPrice.text = this._profileCost.toString();
         this.icon_money.gotoAndStop(this._profileMoneyType + 1);
         if(y >= -this.itemsTileList.y)
         {
            return;
         }
         this.btnLock.scaleY = -1;
         removeEventListener(Event.ENTER_FRAME,this.hidemove);
         addEventListener(Event.ENTER_FRAME,this.showmove);
      }
      
      public function setCreateButtonHint(param1:String) : void
      {
         this.btnCreateChar.data = {"name":param1};
      }
      
      public function setCreateEnabled(param1:Boolean) : void
      {
         this.btnCreateChar.enabled = param1;
      }
      
      protected function onArrowClick(param1:Event) : void
      {
         this.hideMe();
      }
      
      protected function onLocal(param1:String) : void
      {
         this._add_profile_button_text = LocalizationData.getName("add_profile_button_hint_text");
         this._add_profile_button_blocked_text = LocalizationData.getName("add_profile_button_blocked_hint_text");
      }
      
      protected function updateButtonText() : void
      {
         this.btnCreateChar.data = {"name":(this.btnCreateChar.enabled ? this._add_profile_button_text : this._add_profile_button_blocked_text)};
      }
      
      protected function createProfileClick(param1:ButtonEvent) : void
      {
         trace("createProfileClick");
         var _loc2_:Object = {
            "stext":LocalizationData.getName("buy_profile_price_text"),
            "text":LocalizationData.getName("buy_profile_confirmation_text"),
            "dtext":LocalizationData.getName("enter_char_name"),
            "createCost":this._profileCost,
            "createCostType":this._profileMoneyType,
            "onYes":this.acceptCreateProfie
         };
         Message.showMessage(1,"char",_loc2_,true);
      }
      
      protected function acceptCreateProfie(param1:TextField = null) : void
      {
         this.tx.text = param1.text;
         trace("acceptCreateProfie::",this.tx.text);
         ExternalInterface.call("buy_new_profile_clicked",this.tx);
      }
      
      protected function onProfileSelected(param1:Event) : void
      {
         trace("PL:onProfileSelected",this.itemsTileList.selectedIndex);
         if(this.itemsTileList.selectedIndex != -1)
         {
            stackTrace("calledProfileSelected");
            trace("ExternalInterface.call profile_changed");
            ExternalInterface.call("profile_changed",this.itemsTileList.selectedIndex);
         }
      }
      
      protected function showmove(param1:Event) : void
      {
         y += 45;
         if(y >= -this.itemsTileList.y)
         {
            y = -this.itemsTileList.y;
            removeEventListener(Event.ENTER_FRAME,this.showmove);
         }
      }
      
      protected function hidemove(param1:Event) : void
      {
         y -= 45;
         if(y <= -547 + 22)
         {
            y = -547 + 22;
            removeEventListener(Event.ENTER_FRAME,this.hidemove);
         }
      }
   }
}

