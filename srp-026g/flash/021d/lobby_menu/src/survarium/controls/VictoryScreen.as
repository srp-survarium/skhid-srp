package survarium.controls
{
   import com.greensock.TweenLite;
   import flash.display.DisplayObject;
   import flash.display.MovieClip;
   import flash.display.Sprite;
   import flash.events.Event;
   import flash.external.ExternalInterface;
   import flash.text.TextField;
   import flash.utils.clearInterval;
   import flash.utils.setInterval;
   import scaleform.clik.controls.Button;
   import scaleform.clik.controls.ButtonBar;
   import scaleform.clik.data.DataProvider;
   import scaleform.clik.events.ButtonEvent;
   import scaleform.clik.events.ListEvent;
   import scaleform.clik.layout.LayoutData;
   import scaleform.clik.motion.Tween;
   import scaleform.gfx.FocusManager;
   import survarium.data.LocalizationData;
   
   public class VictoryScreen extends MovieClip
   {
      
      public var team1_ponts:MovieClip;
      
      public var team2_ponts:MovieClip;
      
      public var layoutData:LayoutData;
      
      public var best_players_container:MovieClip;
      
      public var statistics_container:MovieClip;
      
      public var score_container:MovieClip;
      
      public var btn_close:Button;
      
      public var textFieldStats:TextField;
      
      public var ds:MovieClip;
      
      public var syncImage:DisplayObject;
      
      public var loading_text:TextField;
      
      public var backImage:DisplayObject;
      
      public var premium_button:Button;
      
      public var victory_background:MovieClip;
      
      public var txAlly:TextField;
      
      public var txEnemy:TextField;
      
      public var txSelectedNickname:TextField;
      
      public var player_rank:MovieClip;
      
      public var txRewardsLabel:TextField;
      
      public var txFoundLabel:TextField;
      
      public var players_list:PlayerList;
      
      public var found_items_list:ButtonBar;
      
      public var item_slot_renderer:Button;
      
      public var item_slot2_renderer:Button;
      
      public var premiumAd:TextField;
      
      public var itemProgressCount:MovieClip;
      
      public var txPremiumLeft:TextField;
      
      protected var tm:int;
      
      protected var str:String = "";
      
      protected var _match_id:uint = 0;
      
      protected var foundRenderers:Array = [];
      
      protected var maxMatchResult:uint = 0;
      
      protected var newWidthSS:Number = 0;
      
      protected var _premiumOptions:Array = [];
      
      public var top_container:MovieClip;
      
      protected var _data:Object;
      
      protected var _victory:Boolean = false;
      
      protected var _lastName:String = "";
      
      public function VictoryScreen()
      {
         super();
         LocalizationData.addTextField(this.txAlly,"label_teamA");
         LocalizationData.addTextField(this.txEnemy,"label_teamB");
         this.premiumAd.text = "";
         this.players_list.addEventListener(ListEvent.INDEX_CHANGE,this.onListIndexChange);
         LocalizationData.addTextField(this.best_players_container.title2.textFieldValueName2,"title_2_value_1");
         LocalizationData.addTextField(this.best_players_container.title2.textFieldValueName2,"title_2_value_1");
         this.best_players_container.title0.x = 220;
         LocalizationData.addTextField(this.best_players_container.title0.textFieldBest,"best");
         LocalizationData.addTextField(this.best_players_container.title0.textFieldTitle,"title_0_player");
         LocalizationData.addTextField(this.best_players_container.title0.textFieldValueName,"title_0_value_0");
         LocalizationData.addTextField(this.best_players_container.title1.textFieldBest,"best");
         LocalizationData.addTextField(this.best_players_container.title1.textFieldTitle,"title_1_player");
         LocalizationData.addTextField(this.best_players_container.title1.textFieldValueName,"title_1_value_0");
         LocalizationData.addTextField(this.best_players_container.title1.textFieldValueName2,"title_1_value_1");
         LocalizationData.addTextField(this.best_players_container.title2.textFieldBest,"best");
         LocalizationData.addTextField(this.best_players_container.title2.textFieldTitle,"title_2_player");
         LocalizationData.addTextField(this.best_players_container.title2.textFieldValueName,"title_2_value_0");
         LocalizationData.addTextField(this.best_players_container.title2.textFieldValueName2,"title_2_value_1");
         LocalizationData.addTextField(this.best_players_container.title3.textFieldBest,"best");
         LocalizationData.addTextField(this.best_players_container.title3.textFieldTitle,"title_3_player");
         LocalizationData.addTextField(this.best_players_container.title3.textFieldValueName,"title_3_value_0");
         LocalizationData.addTextField(this.best_players_container.title3.textFieldValueName2,"title_3_value_1");
         LocalizationData.addButton(this.btn_close,"close");
         LocalizationData.addTextField(this.textFieldStats,"personal_statistics");
         this.player_rank.visible = false;
         var _loc1_:uint = 0;
         while(_loc1_ < 13)
         {
            LocalizationData.addTextField(this.statistics_container["statistics_" + String(_loc1_)].textFieldTitle,"statistics_" + String(_loc1_));
            _loc1_++;
         }
         this.btn_close.addEventListener(ButtonEvent.CLICK,this.closeWindow);
         this.players_list.autoSizeLists = true;
         this.premium_button.addEventListener(ButtonEvent.CLICK,this.showPremiumMessage);
         this.txFoundLabel = this.itemProgressCount ? this.itemProgressCount.txFoundLabel : this.txFoundLabel;
         if(this.txFoundLabel)
         {
            this.txFoundLabel.defaultTextFormat = this.txFoundLabel.getTextFormat();
            LocalizationData.addTextField(this.txFoundLabel,"match_items_found");
         }
         LocalizationData.addTextField(this.txRewardsLabel,"match_rewards");
         this.txRewardsLabel.visible = false;
      }
      
      public function setDropUnlockPositions(param1:Array, param2:uint) : void
      {
         var _loc3_:MovieClip = null;
         var _loc6_:Number = NaN;
         this.maxMatchResult = param2;
         var _loc4_:uint = 0;
         while(_loc4_ < this.foundRenderers.length)
         {
            _loc3_ = this.foundRenderers[_loc4_];
            this.itemProgressCount.removeChild(_loc3_);
            _loc4_++;
         }
         this.foundRenderers = [];
         trace("setDropUnlockPositions::",param1,"max",param2,this.maxMatchResult);
         var _loc5_:uint = 0;
         while(_loc5_ < param1.length)
         {
            _loc3_ = new MCFoundItem();
            _loc3_.itemSlot.x -= 5;
            _loc3_.itemSlot.tooltipRendererName = "SrvProfileTipRendererStyled";
            this.itemProgressCount.addChild(_loc3_);
            _loc6_ = 583;
            _loc3_.x = this.itemProgressCount.track.x + _loc6_ * (param1[_loc5_] / this.maxMatchResult) - 26.1;
            this.foundRenderers.push(_loc3_);
            _loc5_++;
         }
      }
      
      public function setMatchItemsDrop(param1:Array, param2:uint = 0) : void
      {
         var _loc3_:MovieClip = null;
         var _loc8_:Number = NaN;
         trace("setMatchItemsDrop::",param1);
         var _loc4_:uint = 0;
         while(_loc4_ < this.foundRenderers.length)
         {
            _loc3_ = this.foundRenderers[_loc4_];
            _loc3_.itemCircle.visible = false;
            _loc3_.itemSlot.visible = false;
            _loc3_.itemSlot.data = null;
            _loc3_.itemSlot.dragEnabled = false;
            _loc4_++;
         }
         var _loc5_:uint = 0;
         while(_loc5_ < param1.length)
         {
            _loc3_ = this.foundRenderers[_loc5_];
            if(_loc3_)
            {
               _loc3_.itemSlot.data = param1[_loc5_];
            }
            _loc5_++;
         }
         var _loc6_:Number = 583;
         var _loc7_:Sprite = this.itemProgressCount.track.mask;
         _loc7_.width = 0;
         trace("newWidth::",_loc6_,param2 / this.maxMatchResult,_loc8_,"pm",param2,this.maxMatchResult);
         if(param2 > this.maxMatchResult)
         {
            param2 = this.maxMatchResult;
         }
         _loc8_ = _loc6_ * (param2 / this.maxMatchResult);
         this.newWidthSS = _loc8_;
         TweenLite.to(_loc7_,5 * (param2 / this.maxMatchResult),{
            "width":_loc8_,
            "onComplete":this.TweenEnd
         });
         _loc7_.addEventListener(Event.ENTER_FRAME,this.updateUnlocked);
      }
      
      private function updateUnlocked(param1:Event = null) : void
      {
         var _loc4_:MovieClip = null;
         var _loc2_:Sprite = this.itemProgressCount.track.mask;
         trace("updateUnlocked",_loc2_.width);
         var _loc3_:uint = 0;
         while(_loc3_ < this.foundRenderers.length)
         {
            _loc4_ = this.foundRenderers[_loc3_];
            trace("VISIBLE::",_loc3_,_loc4_.x + 26,_loc2_.width + this.itemProgressCount.track.x,"ww::",_loc2_.width,_loc4_.itemCircle.visible);
            if(Boolean(_loc4_ && _loc4_.itemSlot.data) && Boolean(_loc4_.x + 26 <= _loc2_.width + this.itemProgressCount.track.x) && _loc4_.itemCircle.visible == false)
            {
               trace("showIt::",_loc3_);
               _loc4_.itemCircle.visible = true;
               _loc4_.itemSlot.visible = true;
               _loc4_.itemCircle.alpha = _loc4_.itemSlot.alpha = 0;
               TweenLite.to(_loc4_.itemCircle,1,{"alpha":0.05});
               TweenLite.to(_loc4_.itemSlot,1,{"alpha":1});
            }
            _loc3_++;
         }
      }
      
      private function TweenEnd() : void
      {
         trace("TweenEnd");
         var _loc1_:Sprite = this.itemProgressCount.track.mask;
         _loc1_.removeEventListener(Event.ENTER_FRAME,this.updateUnlocked);
      }
      
      protected function createItem() : void
      {
      }
      
      public function setPremiumStore(param1:Array) : void
      {
         this._premiumOptions = param1;
      }
      
      public function closeWindow(param1:Event = null) : void
      {
         trace("closeVS");
         ExternalInterface.call("close_victory_screen");
         FocusManager.setModalClip(null);
         dispatchEvent(new Event(Event.CLOSE,true));
         if(parent)
         {
            parent.removeChild(this);
         }
         this.players_list.team1list.selectedIndex = -1;
         this.players_list.team2list.selectedIndex = -1;
         this.players_list.team1list.validateNow();
         this.players_list.team2list.validateNow();
         this.players_list.addPlayersList([]);
         this.setPlayerData(null);
      }
      
      protected function getSelectedName() : String
      {
         trace("getSelectedName",this.players_list.team1list.selectedIndex,this.players_list.team2list.selectedIndex);
         return this._lastName;
      }
      
      public function setPlayerData(param1:Object) : void
      {
         var _loc2_:uint = 0;
         if(param1)
         {
            this.player_rank.visible = true;
            this.txSelectedNickname.visible = true;
            trace("setPlayerData::",param1.name,param1.level,param1.weapon1_data,param1.weapon2_data);
            this.txSelectedNickname.text = this.getSelectedName();
            this.player_rank.set_rank(param1.level);
            this.item_slot_renderer.data = param1.weapon1_data;
            this.item_slot2_renderer.data = param1.weapon2_data;
            _loc2_ = 0;
            while(_loc2_ < 13)
            {
               if(param1["statistics_" + String(_loc2_)] != undefined)
               {
                  this.statistics_container["statistics_" + String(_loc2_)].textFieldValue.text = param1["statistics_" + String(_loc2_)];
               }
               _loc2_++;
            }
         }
         else
         {
            this.player_rank.visible = false;
            this.txSelectedNickname.visible = false;
            this.item_slot_renderer.data = null;
            this.item_slot2_renderer.data = null;
         }
      }
      
      public function prepare() : void
      {
         this.syncImage.alpha = 1;
         this.syncImage.visible = true;
         this.best_players_container.visible = false;
         this.statistics_container.visible = false;
         this.team1_ponts.visible = this.team2_ponts.visible = false;
         this.ds.visible = false;
         this.backImage.visible = false;
         this.textFieldStats.visible = false;
         this.loading_text.visible = true;
         this.loading_text.defaultTextFormat = this.loading_text.getTextFormat();
         this.tm = setInterval(this.updateText,1000);
         this.score_container.visible = false;
         this.loading_text.text = LocalizationData.getName("statistic_sync_text") + ".";
         this.premiumAd.visible = false;
         this.txPremiumLeft.visible = false;
         this.itemProgressCount.visible = false;
      }
      
      private function showPremiumMessage(param1:ButtonEvent) : void
      {
         this.top_container.visible = true;
         Message.showMessage(12,"premium",{
            "options":this._premiumOptions,
            "onYes":this.hideTop,
            "onNo":this.hideTop
         });
      }
      
      private function hideTop() : void
      {
         this.top_container.visible = false;
      }
      
      public function updatePremiumState() : void
      {
         if(!this._data)
         {
            return;
         }
         var _loc1_:Number = PlayerInfo.premiumState != 0 ? 0 : 1.5;
         trace("updatePremiumState",this._data.statistics_reputation,this._data.statistics_reputation_faction);
         this.set_score_value(this.score_container.score_0,this._data.statistics_exp,this._data.statistics_exp * _loc1_,4);
         if(this._data.statistics_reputation != undefined)
         {
            this.set_score_value(this.score_container.score_1,this._data.statistics_reputation,this._data.statistics_reputation * _loc1_,this._data.statistics_reputation_faction + 5);
            this.score_container.score_1.visible = true;
            this.score_container.score_2.x = this.score_container.score_1.x + 175;
         }
         else
         {
            this.score_container.score_1.visible = false;
            this.score_container.score_2.x = this.score_container.score_0.x + 175;
         }
         this.set_score_value(this.score_container.score_2,this._data.statistics_money,this._data.statistics_money * _loc1_,1);
         this.set_score_value(this.score_container.score_4,this._data.statistics_rating,this._data.statistics_rating + this._data.statistics_rating_delta,10);
         this.premiumAd.visible = false;
         this.premium_button.enabled = true;
         this.txPremiumLeft.text = PlayerInfo.premiumLeft;
         this.txPremiumLeft.visible = PlayerInfo.premiumState != 0;
      }
      
      private function set_score_value(param1:MovieClip, param2:int, param3:int, param4:int, param5:Boolean = false) : void
      {
         var _loc6_:String = null;
         param1.icon.gotoAndStop(param4);
         param1.glow_light.gotoAndStop(this._victory ? 1 : 2);
         if(param5)
         {
            _loc6_ = (param2 > 0 ? "+" : "") + param2.toString();
            param1.textField.text = _loc6_;
         }
         else
         {
            param1.textField.text = param2.toString();
         }
         if(Boolean(param3 - param2) && Boolean(param3))
         {
            param1.textFieldPremium.text = "(" + (param3 - param2 > 0 ? "+" : "") + String(param3 - param2) + ")";
            param1.textFieldPremium.x = param1.textField.x + param1.textField.textWidth + 5;
         }
         else
         {
            param1.textFieldPremium.text = "";
         }
      }
      
      public function setData(param1:Object) : void
      {
         var posX:uint;
         var step:uint;
         var value:Object = param1;
         var set_title_value:Function = function(param1:MovieClip, param2:int, param3:String, param4:String, param5:String = null):void
         {
            param1.icon.gotoAndStop(param2);
            param1.textFieldName.text = param3;
            param1.textFieldValue.text = param4;
            param1.separator.x = param1.textFieldTitle.x + param1.textFieldTitle.width - param1.textFieldTitle.textWidth - 10;
            param1.textFieldValue.x = param1.textFieldValueName.x + param1.textFieldValueName.textWidth + 5;
            param1.size = 195;
            param1.shift = param1.textFieldTitle.textWidth + 10;
            if(param5 != null)
            {
               param1.textFieldValue2.text = param5;
               param1.textFieldValue2.x = param1.textFieldValueName2.x + param1.textFieldValueName2.textWidth + 5;
            }
            param1.center();
         };
         if(!parent)
         {
            trace("setDataVS::failed");
            return;
         }
         trace("setDataVS");
         this._data = value;
         this._victory = value.match_result > 2;
         this._match_id = value.match_id;
         this.players_list.set_local_name(PlayerInfo.nickname);
         if(this.tm != -1)
         {
            clearInterval(this.tm);
            this.tm = -1;
         }
         this.team1_ponts.visible = this.team2_ponts.visible = true;
         FocusManager.setModalClip(this);
         MainScene.activeWindow = this;
         this.loading_text.visible = false;
         this.textFieldStats.visible = false;
         this.backImage.visible = true;
         this.syncImage.visible = false;
         new Tween(500,this.syncImage,{"alpha":0},{"delay":0});
         this.score_container.visible = true;
         this.updatePremiumState();
         posX = 0;
         step = 277;
         if(value.title_0_player)
         {
            set_title_value(this.best_players_container.title0,1,value.title_0_player,value.title_0_value_0);
            this.best_players_container.title0.x = posX + this.best_players_container.title0.shift;
            posX += this.best_players_container.title0.size + this.best_players_container.title0.shift;
            this.best_players_container.title0.visible = true;
         }
         else
         {
            this.best_players_container.title0.x = 220;
            this.best_players_container.title0.visible = false;
         }
         if(value.title_1_player)
         {
            set_title_value(this.best_players_container.title1,2,value.title_1_player,value.title_1_value_0,value.title_1_value_1);
            this.best_players_container.title1.x = posX + this.best_players_container.title1.shift;
            posX += this.best_players_container.title1.size + this.best_players_container.title1.shift;
            this.best_players_container.title1.visible = true;
         }
         else
         {
            this.best_players_container.title1.x = 220;
            this.best_players_container.title1.visible = false;
         }
         if(value.title_2_player)
         {
            set_title_value(this.best_players_container.title2,3,value.title_2_player,value.title_2_value_0,value.title_2_value_1);
            this.best_players_container.title2.x = posX + this.best_players_container.title2.shift;
            posX += this.best_players_container.title2.size + this.best_players_container.title2.shift;
            this.best_players_container.title2.visible = true;
         }
         else
         {
            this.best_players_container.title2.x = 220;
            this.best_players_container.title2.visible = false;
         }
         if(value.title_3_player)
         {
            set_title_value(this.best_players_container.title3,4,value.title_3_player,value.title_3_value_0,value.title_3_value_1);
            this.best_players_container.title3.x = posX + this.best_players_container.title3.shift;
            posX += this.best_players_container.title3.size + this.best_players_container.title3.shift;
            this.best_players_container.title3.visible = true;
         }
         else
         {
            this.best_players_container.title3.x = 220;
            this.best_players_container.title3.visible = false;
         }
         if(this.best_players_container.lastSeparator)
         {
            this.best_players_container.lastSeparator.x = posX;
         }
         this.best_players_container.x = (1221 - posX) / 2 + 30;
         this.best_players_container.visible = true;
         this.statistics_container.visible = true;
         this.ds.visible = true;
         if(value.team1_score != undefined)
         {
            this.team1_ponts.gotoAndStop(value.team1_score + (this._victory ? 23 : 1));
         }
         if(value.team2_score != undefined)
         {
            this.team2_ponts.gotoAndStop(value.team2_score + (this._victory ? 34 : 12));
         }
         if(value.match_result != undefined)
         {
            this.ds.gotoAndStop(value.match_result + 1);
            this.ds.textField.text = LocalizationData.getName(this._victory ? "victory" : "defeat");
         }
         this.itemProgressCount.visible = true;
         this.animateLayout();
         if(value.players)
         {
            this.players_list.removeEventListener(ListEvent.INDEX_CHANGE,this.onListIndexChange);
            this.players_list.addPlayersList(value.players);
            this.players_list.addEventListener(ListEvent.INDEX_CHANGE,this.onListIndexChange);
         }
         if(value.items_found)
         {
            this.found_items_list.visible = true;
            this.found_items_list.width = value.items_found.length * this.found_items_list.buttonWidth;
            this.found_items_list.dataProvider = new DataProvider(value.items_found);
         }
         else
         {
            this.found_items_list.visible = false;
         }
         if(value.items_drop)
         {
            this.setMatchItemsDrop(value.items_drop,value.match_progress);
         }
         else
         {
            this.setMatchItemsDrop([],value.match_progress);
         }
      }
      
      private function updateText() : void
      {
         this.str += ".";
         this.loading_text.text = LocalizationData.getName("statistic_sync_text") + this.str;
         if(this.str.length == 3)
         {
            this.str = "";
         }
      }
      
      private function onListIndexChange(param1:ListEvent) : void
      {
         if(param1.itemData)
         {
            this._lastName = param1.itemData.name;
            trace("items_data_is::id",param1.itemData.id,param1.itemData.name,"|",this.getSelectedName());
            ExternalInterface.call("victory_screen_request_player_data",uint(param1.itemData.id),this._match_id);
         }
      }
      
      private function animateLayout() : void
      {
         var _loc2_:DisplayObject = null;
         var _loc3_:Tween = null;
         var _loc1_:uint = 0;
         while(_loc1_ < this.statistics_container.numChildren)
         {
            _loc2_ = this.statistics_container.getChildAt(_loc1_);
            _loc2_.alpha = 0;
            _loc3_ = new Tween(500,_loc2_,{"alpha":1},{"delay":_loc1_ * 50});
            _loc1_++;
         }
         _loc1_ = 0;
         while(_loc1_ < this.best_players_container.numChildren)
         {
            _loc2_ = this.best_players_container.getChildAt(_loc1_);
            if(_loc2_.visible)
            {
               _loc2_.alpha = 0;
               _loc3_ = new Tween(500,_loc2_,{"alpha":1},{"delay":_loc1_ * 50});
            }
            _loc1_++;
         }
         _loc1_ = 0;
         while(_loc1_ < this.score_container.numChildren)
         {
            _loc2_ = this.score_container.getChildAt(_loc1_);
            if(_loc2_.visible)
            {
               _loc2_.alpha = 0;
               _loc3_ = new Tween(500,_loc2_,{"alpha":1},{"delay":_loc1_ * 50});
            }
            _loc1_++;
         }
      }
   }
}

