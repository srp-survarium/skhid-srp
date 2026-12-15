package survarium.controls
{
   import flash.display.DisplayObject;
   import flash.display.MovieClip;
   import flash.events.Event;
   import flash.events.MouseEvent;
   import flash.external.ExternalInterface;
   import flash.text.TextField;
   import flash.text.TextFormat;
   import flash.utils.getTimer;
   import scaleform.clik.constants.ConstrainMode;
   import scaleform.clik.constants.InvalidationType;
   import scaleform.clik.controls.Button;
   import scaleform.clik.controls.ButtonBar;
   import scaleform.clik.controls.Label;
   import scaleform.clik.core.UIComponent;
   import scaleform.clik.events.ButtonEvent;
   import scaleform.clik.utils.Constraints;
   import scaleform.gfx.MouseEventEx;
   import survarium.Util;
   import survarium.buttons.ButtonPremium;
   import survarium.data.IconContainer;
   import survarium.data.LocalizationData;
   import survarium.gsearch.LobbyGameSearch;
   
   public class StatusPanel extends UIComponent
   {
      
      private static var _iconContainer:IconContainer;
      
      private var _show_query:Boolean = true;
      
      private var _time:int;
      
      private var _margin:uint = 3;
      
      private var _anno_message:String = "";
      
      public var panel_players_block:MovieClip;
      
      public var panel_player:MovieClip;
      
      public var panel_time_block:MovieClip;
      
      public var panel_info_blog:MovieClip;
      
      public var panel_ping_block:MovieClip;
      
      public var panel_message:MovieClip;
      
      public var panel_games_block:MovieClip;
      
      public var profiles_container:MovieClip;
      
      public var lobbyGameSearch:LobbyGameSearch;
      
      public var btn_settings:Button;
      
      public var btn_off:Button;
      
      public var playBtn:Button;
      
      public var btn_add_premium_money:Button;
      
      public var btn_add_regular_money:Button;
      
      public var play_container:MovieClip;
      
      public var background:MovieClip;
      
      public var hintButtonG:Button;
      
      public var hintButtonP:Button;
      
      public var icon_generic:MovieClip;
      
      public var icon_premium:MovieClip;
      
      public var txGeneric:TextField;
      
      public var txPremium:TextField;
      
      public var btn_premium:ButtonPremium;
      
      public var right_corner:MovieClip;
      
      public var left_corner:MovieClip;
      
      public var mid_back:MovieClip;
      
      public var newItemsIcon:MovieClip;
      
      public var labelInfo:Label;
      
      protected var _premiumOptions:Array = [];
      
      protected var _topMenu:MovieClip;
      
      public function StatusPanel()
      {
         super();
         this.btn_premium = this.right_corner.btn_premium;
         this.icon_premium = this.right_corner.icon_premium;
         this.txPremium = this.right_corner.txPremium;
         this.hintButtonP = this.right_corner.hintButtonP;
         this.btn_add_premium_money = this.right_corner.btn_add_premium_money;
         this.icon_generic = this.right_corner.icon_generic;
         this.txGeneric = this.right_corner.txGeneric;
         this.hintButtonG = this.right_corner.hintButtonG;
         this.btn_add_regular_money = this.right_corner.btn_add_regular_money;
         this.playBtn = this.play_container.playBtn;
         this.newItemsIcon.visible = false;
         this.panel_player.textFieldFaction.text = " ";
         this.panel_player.icon.visible = false;
      }
      
      public function setNewItems(param1:uint) : void
      {
         this.newItemsIcon.visible = param1 != 0;
         this.newItemsIcon.textField.text = param1.toString();
         this.newItemsIcon.x = this._topMenu.x + ((this._topMenu.tabPage as ButtonBar).buttonWidth + (this._topMenu.tabPage as ButtonBar).spacing) * 2 - 35;
         this.newItemsIcon.y = this._topMenu.y + 20;
         addChild(this.newItemsIcon);
      }
      
      public function setPremiumStore(param1:Array) : void
      {
         this._premiumOptions = param1;
      }
      
      public function set info_label(param1:String) : void
      {
         this.labelInfo.visible = param1 != "";
         this.labelInfo.setSize(389,33);
         this.labelInfo.validateNow();
         this.labelInfo.text = param1;
      }
      
      public function set show_query(param1:Boolean) : void
      {
         this._show_query = param1;
         this.panel_info_blog.tx_query.visible = param1;
         this.panel_info_blog.query_icon.visible = param1;
      }
      
      public function set active_faction_name(param1:String) : void
      {
         var _loc2_:TextField = this.panel_player.textFieldFaction;
         _loc2_.defaultTextFormat = _loc2_.getTextFormat();
         _loc2_.text = param1;
      }
      
      public function set active_faction(param1:int) : void
      {
         if(param1 != 0)
         {
            this.panel_player.icon.gotoAndStop(param1 + 1);
         }
         else
         {
            this.panel_player.icon.gotoAndStop(1);
         }
         this.panel_player.icon.visible = true;
      }
      
      public function set query(param1:uint) : void
      {
         if(param1 > 0)
         {
            this.panel_info_blog.tx_query.text = param1.toString();
            if(this._show_query && this.panel_info_blog.tx_query.visible == false)
            {
               this.panel_info_blog.tx_query.visible = true;
               this.panel_info_blog.query_icon.visible = true;
            }
         }
         else
         {
            this.panel_info_blog.tx_query.visible = false;
            this.panel_info_blog.query_icon.visible = false;
         }
      }
      
      public function set games(param1:uint) : void
      {
         this.panel_games_block.tx_online.text = Util.getNumberString(param1);
      }
      
      public function set ping(param1:uint) : void
      {
         this.panel_ping_block.textField.text = param1.toString() + LocalizationData.getName("ping_postfix");
      }
      
      public function set player_level(param1:uint) : void
      {
         if(param1 != 100)
         {
            this.panel_player.top_rank_icon.visible = false;
            this.panel_player.txLevel.text = param1.toString();
         }
         else
         {
            this.panel_player.top_rank_icon.visible = true;
            this.panel_player.txLevel.text = "";
         }
      }
      
      public function set progress_hint(param1:String) : void
      {
         this.panel_player.hintButton.data = {"name":param1};
      }
      
      public function set fps(param1:uint) : void
      {
      }
      
      public function set player_progress(param1:uint) : void
      {
         this.panel_player.progress_indicator.value = param1;
      }
      
      public function set players(param1:uint) : void
      {
         this.panel_players_block.tx_online.text = Util.getNumberString(param1);
         invalidate(InvalidationType.RENDERERS);
      }
      
      public function setTopMenu(param1:MovieClip) : void
      {
         this._topMenu = param1;
      }
      
      public function setPlayerName(param1:String) : void
      {
         this.panel_player.textFieldName.text = param1;
      }
      
      public function setStatusInfo(param1:String) : void
      {
      }
      
      public function setAccountInfo(param1:Array) : void
      {
      }
      
      public function setStatusMessage(param1:String, param2:Boolean) : void
      {
         this._anno_message = param1;
         var _loc3_:TextField = this.panel_message.textField;
         _loc3_.text = param1;
         _loc3_.text = _loc3_.getLineText(0);
         var _loc4_:uint = uint(_loc3_.length);
         while(_loc3_.textWidth > _loc3_.width && Boolean(_loc4_))
         {
            _loc3_.getCharBoundaries(_loc4_);
            _loc3_.text = _loc3_.text.substr(0,_loc4_) + "...";
            _loc4_--;
         }
         if(param2)
         {
            this.onClickMessage();
         }
      }
      
      public function setMoneyData(param1:uint, param2:uint) : void
      {
         this.panel_player.hintButton.alpha = 0;
         this.hintButtonG.tipEnabled = false;
         this.hintButtonP.tipEnabled = false;
         this.hintButtonG.data = {"name":param1};
         this.hintButtonP.data = {"name":param2};
         this.txGeneric.text = String(param1);
         this.txPremium.text = String(param2);
         this.hintButtonG.x = this.icon_generic.x;
         this.hintButtonG.y = this.icon_generic.y;
         this.hintButtonG.width = this.icon_generic.width + this.txGeneric.width + 23;
         this.hintButtonP.x = this.icon_premium.x;
         this.hintButtonP.y = this.icon_premium.y;
         this.hintButtonP.width = this.icon_premium.width + this.txPremium.width + 23;
         invalidateData();
      }
      
      public function setFriendsData(param1:Object) : void
      {
      }
      
      public function show_match_making(param1:Boolean) : void
      {
         if(param1)
         {
            this.lobbyGameSearch.reset_sync();
         }
         this.lobbyGameSearch.mouseEnabled = param1;
         this.lobbyGameSearch.visible = param1;
      }
      
      public function setProfileCost(param1:uint, param2:uint) : void
      {
         this.profiles_container.profiles_selector.setProfileCost(param1,param2);
      }
      
      public function selectProfile(param1:uint) : void
      {
         trace("SP::selectProfile",param1);
         this.profiles_container.profiles_selector.selectProfile(param1);
      }
      
      public function setupProfiles(param1:Array) : void
      {
         this.profiles_container.profiles_selector.setupProfiles(param1);
      }
      
      public function onStageResize(param1:Event = null) : void
      {
         trace("onStageResize::");
         invalidate(InvalidationType.SETTINGS);
      }
      
      override protected function configUI() : void
      {
         super.configUI();
         LocalizationData.addButton(this.playBtn,"Play");
         this.panel_games_block = this.mid_back.getChildByName("panel_games_block") as MovieClip;
         this.panel_players_block = this.mid_back.getChildByName("panel_players_block") as MovieClip;
         constraints.addElement("btn_settings",this.btn_settings,Constraints.RIGHT);
         constraints.addElement("btn_off",this.btn_off,Constraints.RIGHT);
         constraints.addElement("play_container",this.play_container,Constraints.CENTER_H);
         constraints.addElement("mid_back",this.mid_back,Constraints.CENTER_H);
         constraints.addElement("panel_info_blog",this.panel_info_blog,Constraints.RIGHT);
         constraints.addElement("panel_player",this.panel_player,Constraints.LEFT);
         constraints.addElement("panel_time_block",this.panel_time_block,Constraints.RIGHT);
         constraints.addElement("panel_ping_block",this.panel_ping_block,Constraints.RIGHT);
         constraints.addElement("panel_message",this.panel_message,Constraints.LEFT);
         constraints.addElement("lobbyGameSearch",this.lobbyGameSearch,Constraints.CENTER_H);
         constraints.addElement("profiles_container",this.profiles_container,Constraints.LEFT);
         constraints.addElement("right_corner",this.right_corner,Constraints.RIGHT);
         constraints.addElement("left_corner",this.left_corner,Constraints.LEFT);
         if(this._topMenu)
         {
            this._topMenu.y = -5;
            addChildAt(this._topMenu,getChildIndex(this.play_container) - 1);
            constraints.addElement("top_menu",this._topMenu,Constraints.CENTER_H);
         }
         this.btn_premium.enabled = true;
         this.btn_premium.addEventListener(ButtonEvent.CLICK,this.showPremiumMessage);
         this.btn_add_regular_money.enabled = false;
         this.btn_add_premium_money.enabled = false;
         this.btn_add_premium_money.addEventListener(ButtonEvent.CLICK,this.onPremiumMoneyAddClick);
         var _loc1_:Date = new Date();
         this._time = getTimer() - _loc1_.milliseconds - int(_loc1_.seconds) * 1000;
         this.updateTime();
         this.btn_settings.addEventListener(MouseEvent.CLICK,this.onClickSettings);
         this.btn_off.addEventListener(MouseEvent.CLICK,this.onClickOff);
         this.playBtn.addEventListener(ButtonEvent.CLICK,this.play_button_clicked);
         addEventListener(Event.ENTER_FRAME,this.onEnterFrame);
         this.panel_player.top_rank_icon.mouseEnabled = false;
         this.panel_player.top_rank_icon.visible = false;
         this.lobbyGameSearch.mouseEnabled = false;
         this.lobbyGameSearch.visible = false;
         this.profiles_container.profiles_selector.addEventListener(MouseEvent.CLICK,this.showProfilesList);
         this.panel_player.addEventListener(MouseEvent.CLICK,this.showProfilesList);
         stage.addEventListener(MouseEvent.CLICK,this.hideProfilesList);
         this.btn_settings.tooltipRendererName = "SrvProfileTipRenderer";
         this.btn_off.tooltipRendererName = "SrvProfileTipRenderer";
         LocalizationData.addTextField(this.panel_player.textFieldLevel,"LEVEL");
         LocalizationData.addCallback(this.updateButtons,"btn_settings_label");
         this.panel_ping_block.visible = false;
         trace("addStageListwner");
         stage.addEventListener(Event.RESIZE,this.onStageResize);
         this.profiles_container.enabled = false;
         this.profiles_container.mouseEnabled = false;
         this.profiles_container.visible = false;
         var _loc2_:TextFormat = this.panel_player.textFieldLevel.getTextFormat();
         _loc2_.size += 2;
         this.panel_player.textFieldLevel.setTextFormat(_loc2_);
         this.panel_player.textFieldLevel.defaultTextFormat = _loc2_;
      }
      
      private function onPremiumMoneyAddClick(param1:Event) : void
      {
         ExternalInterface.call("go_to_store");
      }
      
      private function showPremiumMessage(param1:ButtonEvent) : void
      {
         Message.showMessage(12,"premium",{"options":this._premiumOptions});
      }
      
      protected function updateButtons(param1:*, param2:*) : void
      {
         this.btn_settings.data = {"name":LocalizationData.getName("btn_settings_label")};
         this.btn_off.data = {"name":LocalizationData.getName("btn_exit_label")};
      }
      
      override protected function draw() : void
      {
         var _loc3_:int = 0;
         var _loc4_:Number = NaN;
         var _loc1_:Number = 1;
         var _loc2_:Number = 0;
         if(MainScene.stageWidth / MainScene.stageHeight < 1.85)
         {
            this.right_corner.bridge_top_panel.visible = true;
            this.left_corner.bridge_top_panel.visible = true;
            _loc3_ = Math.min(MainScene.stageWidth,1920);
            _loc4_ = _height / scaleY;
            if(MainScene.stageWidth / MainScene.stageHeight < 1.4)
            {
               _loc2_ -= 0.1;
            }
         }
         else
         {
            this.right_corner.bridge_top_panel.visible = false;
            this.left_corner.bridge_top_panel.visible = false;
            _loc3_ = MainScene.stageWidth;
            _loc4_ = _height / scaleY;
         }
         if(isInvalid(InvalidationType.SETTINGS))
         {
            setActualSize(_loc3_ / _loc1_,_loc4_);
            setSize(_loc3_ / _loc1_,_loc4_);
            constraints.update(_loc3_ / (_loc1_ - _loc2_),_loc4_);
         }
         var _loc5_:Number = 1;
         if(MainScene.stageWidth / MainScene.stageHeight < 1.85)
         {
            setActualScale(_loc5_ - _loc2_,_loc5_ - _loc2_);
         }
         if(isInvalid(InvalidationType.SIZE))
         {
            if(!this.background)
            {
            }
         }
         this.labelInfo.x = this.left_corner.x + 53;
         this.labelInfo.y = this.left_corner.height * scaleY - 31;
         this.hintButtonG.width = this.icon_generic.width + this.txGeneric.width + 23;
         this.hintButtonP.width = this.icon_premium.width + this.txPremium.width + 23;
      }
      
      override protected function preInitialize() : void
      {
         constraints = new Constraints(this,ConstrainMode.COUNTER_SCALE);
      }
      
      protected function hideProfilesList(param1:Event) : void
      {
         if(!this.profiles_container.contains(param1.target as DisplayObject) && this.profiles_container.profiles_selector.y > -this.profiles_container.profiles_selector.height)
         {
            this.profiles_container.profiles_selector.hideMe();
         }
      }
      
      protected function showProfilesList(param1:Event) : void
      {
         if(!this.profiles_container.profiles_selector.y <= this.profiles_container.profiles_selector.height)
         {
            this.profiles_container.profiles_selector.showMe();
         }
      }
      
      protected function play_button_clicked(param1:ButtonEvent) : void
      {
         this.playBtn.selected = false;
         this.playBtn.focused = 0;
         ExternalInterface.call("play_button_clicked");
      }
      
      protected function onClickOff() : void
      {
         var _loc1_:Object = {
            "text":LocalizationData.getName("game_exit_message"),
            "onYes":this.callExit,
            "label_ok":LocalizationData.getName("yes"),
            "label_cancel":LocalizationData.getName("no")
         };
         Message.showMessage(1,"apply",_loc1_,true);
      }
      
      protected function callExit() : void
      {
         ExternalInterface.call("power_off_button_click");
      }
      
      protected function onClickSettings() : void
      {
         ExternalInterface.call("show_settings");
      }
      
      protected function onClickMessage(param1:MouseEventEx = null) : void
      {
         if(!param1 || param1.buttonIdx == 0)
         {
            Message.showMessage(0,"anno",{"text":this._anno_message},true);
         }
      }
      
      protected function onFriendsClick(param1:Event) : void
      {
         var _loc2_:MovieClip = this.parent["friendsMenu"];
         _loc2_.visible = !_loc2_.visible;
      }
      
      protected function onInfoClick(param1:MouseEvent) : void
      {
      }
      
      protected function onEnterFrame(param1:Event) : void
      {
         if(getTimer() - this._time >= 60000)
         {
            this._time = getTimer();
            this.updateTime();
         }
      }
      
      protected function updateTime() : void
      {
         var _loc1_:Date = new Date();
         this.panel_time_block.txTime.text = Util.getZeroString(_loc1_.hours,2) + ":" + Util.getZeroString(_loc1_.minutes,2);
      }
   }
}

