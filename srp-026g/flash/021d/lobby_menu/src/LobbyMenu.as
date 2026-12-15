package
{
   import flash.display.Bitmap;
   import flash.display.BitmapData;
   import flash.display.DisplayObject;
   import flash.display.MovieClip;
   import flash.display.Sprite;
   import flash.events.Event;
   import flash.events.KeyboardEvent;
   import flash.events.MouseEvent;
   import flash.external.ExternalInterface;
   import flash.geom.Point;
   import flash.text.Font;
   import flash.text.TextField;
   import flash.text.TextFieldAutoSize;
   import flash.text.TextFieldType;
   import flash.utils.clearTimeout;
   import flash.utils.setTimeout;
   import scaleform.clik.controls.Label;
   import scaleform.clik.controls.TileList;
   import scaleform.clik.events.ButtonEvent;
   import scaleform.clik.events.IndexEvent;
   import scaleform.clik.events.ListEvent;
   import scaleform.clik.layout.Layout;
   import scaleform.clik.layout.LayoutData;
   import scaleform.clik.managers.DragManager;
   import scaleform.gfx.Extensions;
   import scaleform.gfx.FocusManager;
   import scaleform.gfx.MouseCursorEvent;
   import survarium.ammo.AmmoShareLite;
   import survarium.char.CharWindow;
   import survarium.chat.LobbyChat;
   import survarium.controls.DragRegion;
   import survarium.controls.FiltersWindow;
   import survarium.controls.GangShop;
   import survarium.controls.InventoryList;
   import survarium.controls.ItemCompare;
   import survarium.controls.Message;
   import survarium.controls.PanelBackground;
   import survarium.controls.PlayerInfo;
   import survarium.controls.PlayerRanking;
   import survarium.controls.SrvContextMenu;
   import survarium.controls.StatusPanel;
   import survarium.controls.TopMenu;
   import survarium.controls.VictoryScreen;
   import survarium.data.IconContainer;
   import survarium.data.ItemDescriptor;
   import survarium.data.LocalizationData;
   import survarium.data.PropertiesDescriptor;
   import survarium.friends.FriendsMenu;
   import survarium.friends.SquadList;
   import survarium.gsearch.LobbyGameLoad;
   import survarium.messages.MessageAnnounce;
   import survarium.messages.MessageApply;
   import survarium.messages.MessageAsk;
   import survarium.messages.MessageAskRelocate;
   import survarium.messages.MessageAskReroll;
   import survarium.messages.MessageAskSell;
   import survarium.messages.MessageBox;
   import survarium.messages.MessageCreateChar;
   import survarium.messages.MessageExit;
   import survarium.messages.MessageNoClose;
   import survarium.messages.MessageQuestInfo;
   import survarium.paperdoll.PaperDollSlot;
   import survarium.quest.QuestList;
   
   public class LobbyMenu extends MovieClip
   {
      
      public static var profileCost:uint;
      
      public static var id:LobbyMenu;
      
      public static var scaleFactor:Number = 1;
      
      public var item_control:SrvSelectedItemControl;
      
      public var bottom_panel:SrvBottomPanel;
      
      public var _itemDescriptor:ItemDescriptor;
      
      public var try_relocate_item:Function;
      
      public var shop_ready:Function;
      
      public var try_relocate_perk:Function;
      
      public var top_background:PanelBackground;
      
      public var topMenu:TopMenu;
      
      public var statusPanel:StatusPanel;
      
      public var inventory_list:InventoryList;
      
      public var shop_list:GangShop;
      
      public var lobbyGameLoad:LobbyGameLoad;
      
      public var ranking:PlayerRanking;
      
      public var chat:LobbyChat;
      
      public var victory_screen:VictoryScreen;
      
      public var friendsMenu:FriendsMenu;
      
      public var player_profile:SrvPlayerProfile;
      
      public var charWindow:CharWindow;
      
      public var messagesBar:TileList;
      
      public var questWindow:SrvQuestWindow;
      
      public var squadList:SquadList;
      
      public var questList:QuestList;
      
      public var dragRegion:DragRegion;
      
      protected var _lasm:String = "";
      
      protected var _tm:int = -1;
      
      protected var _back_sprites:MovieClip;
      
      protected var _top_container:MovieClip = new MovieClip();
      
      protected var _top2_container:MovieClip = new MovieClip();
      
      protected var _last_fps:uint = 0;
      
      protected var _importantMessages:Array = new Array();
      
      protected var _reports:Array = new Array();
      
      protected var _quests:Array = new Array();
      
      protected var _back_back:Sprite = new BackBlack();
      
      protected var _time:int = 0;
      
      protected var _layout:Layout;
      
      protected var _iconContainer_profile:IconContainer;
      
      protected var _equipment_i:IconContainer;
      
      protected var _ammo_i:IconContainer;
      
      protected var _weapons_i:IconContainer;
      
      protected var _modifiers_i:IconContainer;
      
      protected var _superHeight:uint = 1080;
      
      protected var _superWidth:uint = 1920;
      
      protected var _load_images:Array = [Level1_day,Level2_day,Level3_day,Level3_evn,Level3_rain,Level4_day,Level1_rain,Level1_evn,Level2_rain,Level2_evn,Level4_rain,Level4_evn,Level5_day,Level5_rain,Level5_evn,Level6_day,Level6_rain,Level6_evn];
      
      protected var _invitesTemp:uint = 0;
      
      protected var _playerRequestTarget:MovieClip;
      
      protected var lastClick:Number = 0;
      
      protected var messageIndex:uint = 0;
      
      protected var _friendInvites:Array = [];
      
      protected var _messageIndex:int = 0;
      
      protected var _isWheeled:Boolean = false;
      
      public function LobbyMenu()
      {
         super();
         id = this;
         MainScene.stage = this;
         this.init();
         this.setlayout();
      }
      
      public static function get stageWidth() : Number
      {
         return id.stage.stageWidth / id.scaleX;
      }
      
      public static function get stageHeight() : Number
      {
         return id.stage.stageHeight / id.scaleY;
      }
      
      public static function getInstance() : LobbyMenu
      {
         return id;
      }
      
      private function init() : void
      {
         var _loc3_:Font = null;
         this.top_background = new SrvPanelBackground();
         this.topMenu = new SrvTopMenu();
         this.lobbyGameLoad = new SrvLobbyGameLoad();
         this.ranking = new SrvPlayerRanking();
         this.victory_screen = new SrvVictoryScreen();
         this.friendsMenu = new SrvFriendsMenu();
         this.item_control = new SrvSelectedItemControl();
         this.item_control.addEventListener(Event.CLOSE,this.onCardCloseButton);
         this.dragRegion = new SrvDragRegion();
         this.bottom_panel = new SrvBottomPanel();
         this.charWindow = new SrvCharWindow();
         this.player_profile = new SrvPlayerProfile();
         this.chat = new SrvLobbyChat();
         this.inventory_list = new SrvInventoryList();
         this.inventory_list.name = "inventory_list";
         this.shop_list = new SrvGangShop();
         this.shop_list.name = "inventory_list";
         this.questWindow = new SrvQuestWindow();
         this.questWindow.addEventListener(Event.CONNECT,this.showActivedQuestList);
         this.squadList = new SrvSquadList();
         this.questList = new SrvQuestList();
         this.questWindow.register_external_renderer(this.questList);
         this.chat.tapPageRenderer = this.bottom_panel.tabsBar;
         this.shop_list.registerReputationsContainer(this.questWindow);
         addChild(this.top_background);
         addChild(this.dragRegion);
         addChild(this.charWindow);
         addChild(this.player_profile);
         addChild(this.friendsMenu);
         addChild(this.victory_screen);
         this.victory_screen.top_container = this._top_container;
         addChild(this.chat);
         addChild(this.ranking);
         addChild(this.lobbyGameLoad);
         addChild(this.shop_list);
         addChild(this.inventory_list);
         addChild(this.questList);
         addChild(this.squadList);
         addChild(this.questWindow);
         addChild(this.item_control);
         addChild(this.bottom_panel);
         this.questWindow.visible = false;
         this.friendsMenu.addEventListener(Event.CONNECT,this.onRequstPlayers);
         this.squadList.addEventListener(Event.CONNECT,this.onRequstPlayers);
         this.player_profile.visible = false;
         this.player_profile.profileItems.addEventListener(ListEvent.ITEM_ROLL_OVER,this.onPaperDollItemRollOver);
         this.player_profile.profileItems.addEventListener(ListEvent.ITEM_ROLL_OUT,this.onPaperDollItemRollOut);
         this.player_profile.profileItems.addEventListener(ListEvent.ITEM_CLICK,this.onPaperDollItemClick);
         this.player_profile.profileItems.addEventListener(Event.COMPLETE,this.updateItemCard);
         SrvContextMenu.registerStage(stage);
         SrvContextMenu.setPatternt(new ContextPattern());
         DragManager.init(this.stage);
         Message.registerMessage("ask",MessageAsk);
         Message.registerMessage("askr",MessageAskRelocate);
         Message.registerMessage("premium",SrvMessagePremium);
         Message.registerMessage("asks",MessageAskSell);
         Message.registerMessage("debug",MessageBox);
         Message.registerMessage("reroll",MessageAskReroll);
         Message.registerMessage("anno",MessageAnnounce);
         Message.registerMessage("apply",MessageApply);
         Message.registerMessage("exit",MessageExit);
         Message.registerMessage("ok",MessageBox);
         Message.registerMessage("char",MessageCreateChar);
         Message.registerMessage("quest_selector",MessageQuestReplace);
         Message.registerBackground(BackBlack);
         Message.registerMessage("debug",MessageBox);
         Message.registerMessage("noclose",MessageNoClose);
         Message.registerMessage("sync",SrvSyncClip);
         Message.registerMessage("quest_message",MessageQuestInfo);
         Message.registerMessage("invite",SrvInviteMessage);
         Message.registerMessage("message_unlock",MessageUnlock);
         stage.addChild(this._top_container);
         stage.addChild(this._top2_container);
         Message.initStage(this._top_container);
         this.bottom_panel.btn_friends.tooltipRendererName = "SrvProfileTipRenderer";
         LocalizationData.addCallback(this.updateButtonsLocal,"btn_friends");
         this.bottom_panel.btn_friends.addEventListener(ButtonEvent.CLICK,this.toggleFriends);
         this.bottom_panel.buttons_block.btn1.enabled = false;
         this.bottom_panel.buttons_block.btn2.addEventListener(ButtonEvent.CLICK,this.toggleInvites);
         this.bottom_panel.buttons_block.btn3.addEventListener(ButtonEvent.CLICK,this.toggleReports);
         this.bottom_panel.buttons_block.btn1.tooltipRendererName = "SrvProfileTipRenderer";
         this.bottom_panel.buttons_block.btn2.tooltipRendererName = "SrvProfileTipRenderer";
         this.bottom_panel.buttons_block.btn3.tooltipRendererName = "SrvProfileTipRenderer";
         this.friendsMenu.addEventListener(Event.CLOSE,this.onFrClose);
         this.shop_list.addEventListener(GangShop.NEW_ITEMS_COUNT_CHANGED,this.onNewItemsCountChange);
         this.inventory_list.addEventListener(GangShop.NEW_ITEMS_COUNT_CHANGED,this.inventoryItemUnlocked);
         this.squadList.visible = true;
         this.victory_screen.visible = false;
         this.friendsMenu.visible = false;
         this.item_control.visible = false;
         this.item_control.setInventory(this.inventory_list);
         DragRegion.playerProfile = this.player_profile;
         stage.addEventListener(KeyboardEvent.KEY_DOWN,this.onKeyDownStage);
         stage.addEventListener(KeyboardEvent.KEY_UP,this.onKeyUpStage);
         stage.addEventListener(MouseCursorEvent.CURSOR_CHANGE,this.onChangeCursor);
         this.parseSpriteSheets();
         this.item_control.setModifiersIcons(this._modifiers_i);
         this._itemDescriptor = new ItemDescriptor("InventoryItems");
         this.inventory_list.registerItemDescriptor(this._itemDescriptor);
         this.inventory_list.registerDragListener(this.player_profile.onDrag);
         this.player_profile.registerIconContainerProfile(this._iconContainer_profile);
         this.player_profile.registerInventory(this.inventory_list);
         this.player_profile.profileItems.share_ammo.registerShop(this.shop_list);
         this.shop_list.registerItemDescriptor(this._itemDescriptor);
         this.shop_list.registerDragListener(this.player_profile.onDrag);
         this.shop_list.registerBuyFunction(this.try_buy_item);
         this.shop_list.setInventory(this.inventory_list);
         this.questWindow.register_inventory(this.inventory_list);
         stage.addEventListener(Event.RESIZE,this.onStageResize);
         this.statusPanel = new SrvStatusPanel();
         var _loc1_:Label = new LabelMaintence();
         _loc1_.autoSize = TextFieldAutoSize.LEFT;
         _loc1_.mouseEnabled = false;
         _loc1_.visible = false;
         addChild(_loc1_);
         this.statusPanel.labelInfo = _loc1_;
         addChild(this.statusPanel);
         this.statusPanel.setTopMenu(this.topMenu);
         this.topMenu.tabPage.buttonWidth = 100;
         this.statusPanel.background = this.top_background;
         stage.addEventListener(MouseEvent.MOUSE_WHEEL,this.onMouseFnx);
         addEventListener(MouseEvent.MOUSE_UP,this.onMouseStageClick);
         addEventListener(MouseEvent.DOUBLE_CLICK,this.onMouseStageClickDouble);
         this.inventory_list.item_control = this.item_control;
         this.set_props_data([{
            "prop_id":0,
            "prop_icon":1,
            "prop_name":"prop_name",
            "description":"description",
            "postfix":"",
            "comparable":true,
            "max_value":100,
            "min_value":0,
            "direction":1
         }]);
         AmmoShareLite.setItemCard(this.item_control);
         trace("Lobby::fonts_embed");
         var _loc2_:Array = Font.enumerateFonts();
         for each(_loc3_ in _loc2_)
         {
            trace(_loc3_.fontName + ":" + _loc3_.fontType);
         }
         if(Extensions.isGFxPlayer)
         {
            setTimeout(this.test_chat_messsage,16000);
         }
      }
      
      public function lock_paperdoll(param1:Boolean) : void
      {
         this.topMenu.lockInventory(param1);
      }
      
      private function showActivedQuestList(param1:Event) : void
      {
         if(!this.questWindow.visible)
         {
            this.show_quests_toggle();
         }
      }
      
      public function set_item_props_data(param1:Array) : void
      {
         trace("set_item_props_data::",param1.length);
         var _loc2_:PropertiesDescriptor = new PropertiesDescriptor("properties");
         _loc2_.setPropertiesDictionary(param1);
         this.item_control.item_compare.setPropsDescriptor(_loc2_);
         this.item_control.setPropsDescriptor(_loc2_);
         this.charWindow.setPropsDescriptor(_loc2_);
      }
      
      public function set_props_data(param1:Array) : void
      {
         trace("set_props_data::",param1.length);
         var _loc2_:PropertiesDescriptor = new PropertiesDescriptor("properties");
         _loc2_.setPropertiesDictionary(param1);
         this.item_control.item_compare.setPropsDescriptor(_loc2_);
         this.item_control.setPropsDescriptor(_loc2_);
         this.charWindow.setPropsDescriptor(_loc2_);
      }
      
      private function updateItemCard(param1:Event) : void
      {
         trace("Lobby::updateItemCard",param1.target,param1.currentTarget);
         this.item_control.updateSelectedItem(param1.target);
      }
      
      private function inventoryItemUnlocked(param1:Event) : void
      {
         trace("inventoryItemUnlocked");
         this.shop_list.unclockItem();
         this.updateNewItems(this.shop_list.getNewItems());
      }
      
      private function onNewItemsCountChange(param1:Event) : void
      {
         this.updateNewItems(this.shop_list.getNewItems());
      }
      
      public function updateNewItems(param1:uint) : void
      {
         this.statusPanel.setNewItems(param1);
      }
      
      private function onMouseStageClickDouble(param1:MouseEvent) : void
      {
         trace("Lobby::onMouseStageClickDouble");
      }
      
      private function test_sync_screen() : void
      {
         this.show_match_making(true);
      }
      
      private function test_sync_screen1() : void
      {
         this.set_mm_sync_state("AAAA");
      }
      
      private function test_sync_screen2() : void
      {
         this.set_mm_sync_state("BBBB");
      }
      
      private function testUnclokedFaction() : void
      {
         trace("testUnclokedFaction");
         var _loc1_:Object = {
            "faction_id":4,
            "label":"Рептилоиды",
            "message_body":"Вы открыли путь к солнцу",
            "type":2
         };
         this.add_important_message(_loc1_);
      }
      
      private function testUnclokedFaction2() : void
      {
         trace("testUnclokedFaction");
         var _loc1_:Object = {
            "faction_id":1,
            "label":"Доктор Сринтус",
            "message_body":"Мантра очищена",
            "type":2
         };
         this.add_important_message(_loc1_);
      }
      
      private function testInviteToSquad() : void
      {
         trace("testInviteToSquad");
         var _loc1_:Object = {
            "id":23 + this._invitesTemp,
            "sender_name":"Доктор Сринтус" + this._invitesTemp,
            "message_body":"сквадиеще",
            "type":1
         };
         this.add_important_message(_loc1_);
         ++this._invitesTemp;
         if(this._invitesTemp < 7)
         {
            setTimeout(this.testInviteToSquad,500);
         }
      }
      
      private function testInviteToSquad2() : void
      {
         trace("testInviteToSquad2");
         var _loc1_:Object = {
            "id":2,
            "sender_name":"Timka2",
            "message_body":"Vazzap2",
            "type":1
         };
         this.remove_important_message(23);
      }
      
      public function add_squad_invite(param1:Object) : void
      {
         trace("add_squad_invite");
         this.bottom_panel.addIvite(param1);
      }
      
      private function testPremiumSettings() : void
      {
         this.set_premium_state(1,"Prono");
         var _loc1_:Array = [];
         _loc1_.push({
            "id":1,
            "label":"НА 1 Д.",
            "value2":"24ч",
            "value":131415,
            "money_type":1,
            "discount":"-5%"
         });
         _loc1_.push({
            "id":2,
            "label":"НА 2 Д.",
            "value2":"72ч",
            "value":101112,
            "money_type":1,
            "discount":"-10%"
         });
         _loc1_.push({
            "id":3,
            "label":"НА неделю",
            "value2":"7д",
            "value":789,
            "money_type":1,
            "discount":"-20%"
         });
         _loc1_.push({
            "id":4,
            "label":"НА 3 месяца",
            "value2":"90д",
            "value":456,
            "money_type":1,
            "discount":"-35%"
         });
         _loc1_.push({
            "id":5,
            "label":"НА ГОД",
            "value2":"365д",
            "value":123,
            "money_type":1,
            "discount":"-50%"
         });
         this.set_premium_store(_loc1_);
      }
      
      private function onRequstPlayers(param1:Event) : void
      {
         trace("onRequstPlayers",param1.target);
         this._playerRequestTarget = param1.target as MovieClip;
      }
      
      private function testIMChange(param1:Event) : void
      {
         this.test_important_messsage2();
      }
      
      private function testQuestChange(param1:Event) : void
      {
         trace("testQuestChange::",param1);
         var _loc2_:Array = [];
         _loc2_.push({
            "faction_id":1,
            "quest_icon":0,
            "quest_label":"ex1TraQuestRRR",
            "text":"1Sil\'veple la mue de cuartassone vi sonne juperne \nel cracasson si\nnme fur majleminto.",
            "reward":[{
               "type":0,
               "amount":6500
            },{
               "type":1,
               "amount":50,
               "param":1
            },{
               "type":2,
               "amount":50,
               "param":2
            },{
               "type":3,
               "amount":50,
               "param":82
            }],
            "task":{
               "text":"*KILL BIL/n\nL1",
               "hint_text":"ARE YOU STUPID? KILL \nTHE FUCKING BILL",
               "progress":0,
               "amount":2
            },
            "tasks":[{
               "text":"*KILL BIL/n\nL1",
               "hint_text":"ARE YOU STUPID? KILL \nTHE FUCKING BILL",
               "progress":0,
               "amount":2
            }],
            "info":"WarningText",
            "time_limit":50
         });
         _loc2_.push({
            "faction_id":1,
            "quest_icon":1,
            "quest_label":"ex2TraQuestRRR",
            "text":"2Sil\'veple la mue de cuartassone vi sonne jup\nerne el cracasson sinme fur majleminto.",
            "reward":[{
               "type":3,
               "amount":40,
               "param":68
            },{
               "type":1,
               "amount":40,
               "param":1
            },{
               "type":0,
               "amount":40
            },{
               "type":2,
               "amount":40,
               "param":2
            }],
            "task":{
               "text":"*KILL BILL2",
               "hint_text":"ARE YOU STUPID? KILL THE FUCKING BILL",
               "progress":0,
               "amount":1
            },
            "tasks":[{
               "text":"*KILL BIL/n\nL1",
               "hint_text":"ARE YOU STUPID? KILL \nTHE FUCKING BILL",
               "progress":0,
               "amount":2
            }],
            "info":"WarningText",
            "time_limit":60 * 120
         });
         trace("testQuestChange::",_loc2_.length);
         this.show_quest_selector(_loc2_);
      }
      
      public function set_premium_state(param1:uint, param2:String) : void
      {
         PlayerInfo.premiumState = param1;
         PlayerInfo.premiumLeft = param2;
         this.statusPanel.btn_premium.stateIndex = param1;
         this.statusPanel.btn_premium.label = param2;
         if(this.victory_screen.visible)
         {
            this.victory_screen.updatePremiumState();
         }
      }
      
      public function set_premium_store(param1:Array) : void
      {
         this.statusPanel.setPremiumStore(param1);
         this.victory_screen.setPremiumStore(param1);
      }
      
      public function set_squad_commander_mode(param1:Boolean) : void
      {
         PlayerInfo.commander = param1;
         this.statusPanel.playBtn.label = param1 == true ? LocalizationData.getName("Play") : LocalizationData.getName("btn_ready");
      }
      
      public function show_squad(param1:Boolean) : void
      {
      }
      
      public function set_squad_player_type(param1:uint, param2:uint) : void
      {
         this.squadList.set_squad_player_type(param1,param2);
      }
      
      public function set_squad_player(param1:uint, param2:String, param3:uint, param4:Boolean, param5:uint = 0) : void
      {
         this.squadList.set_squad_player(param1,param3,param2,param4,param5);
      }
      
      public function remove_squad_player(param1:uint) : void
      {
         this.squadList.remove_squad_player(param1);
      }
      
      public function set_warning_text(param1:String) : void
      {
         this.statusPanel.info_label = param1;
      }
      
      private function onQuestTxClick(param1:MouseEvent) : void
      {
         this.clear_quests();
         this.test_quest_messsage();
      }
      
      protected function test_victory_screenData() : void
      {
         var _loc1_:Object = {
            "title_1_player":"fsdfsdfsdfdsfsdffsdfsdfsdfsdfsdfsd",
            "title_1_value_0":22,
            "title_0_player":"ewrwerw0",
            "title_0_value_0":22,
            "title_2_player":"ewrwerw2",
            "title_2_value_0":22,
            "title_3_player":"ewrwerw3",
            "title_3_value_0":22,
            "team1_score":0,
            "team2_score":0,
            "statistics_reputation":22,
            "statistics_reputation_faction":2,
            "statistics_exp":150,
            "statistics_money":123,
            "statistics_rating":126,
            "statistics_rating_delta":11,
            "items_drop":[{
               "dict_id":25,
               "condition_or_stack":3
            },{
               "dict_id":27,
               "condition_or_stack":3
            },{
               "dict_id":68,
               "condition_or_stack":3
            }],
            "match_progress":800
         };
         this.set_drop_items_properties([1000,5000,9000],15000);
         if(!_loc1_.players)
         {
            _loc1_.players = this.get_temp_players();
         }
         this.fill_victory_screen(_loc1_);
         var _loc2_:Array = [{
            "faction_id":1,
            "bonus":22
         }];
         this.set_faction_bonus(_loc2_);
      }
      
      private function get_temp_players() : Array
      {
         return [{
            "id":0,
            "team":0,
            "name":"Shrэder",
            "kills":12,
            "deaths":22,
            "ping":22,
            "artifacts":33,
            "rank":Math.random() * 99
         },{
            "id":0,
            "team":1,
            "name":"Jibbie&Huide",
            "kills":23,
            "deaths":18,
            "ping":22,
            "artifacts":33,
            "rank":Math.random() * 99
         },{
            "id":0,
            "team":1,
            "name":"Jibbie&Huide2",
            "kills":23,
            "deaths":18,
            "ping":22,
            "artifacts":33,
            "rank":Math.random() * 99
         },{
            "id":0,
            "team":1,
            "name":"Jibbie&Huide3",
            "kills":23,
            "deaths":18,
            "ping":22,
            "artifacts":33,
            "rank":Math.random() * 99
         },{
            "id":0,
            "team":0,
            "name":"Where\'sYourWaterDude",
            "kills":12,
            "deaths":43,
            "ping":22,
            "artifacts":33,
            "rank":Math.random() * 99
         },{
            "id":0,
            "team":1,
            "name":"Krepish1998",
            "kills":1,
            "deaths":12,
            "ping":22,
            "artifacts":33,
            "rank":Math.random() * 99
         },{
            "id":0,
            "team":1,
            "name":"Tongar",
            "kills":78,
            "deaths":2,
            "ping":22,
            "artifacts":12,
            "rank":Math.random() * 99
         },{
            "id":0,
            "team":1,
            "name":"Ashtar",
            "kills":0,
            "deaths":14,
            "ping":22,
            "artifacts":12,
            "rank":Math.random() * 99
         }];
      }
      
      protected function test_victory_screen() : void
      {
         PlayerInfo.nickname = "Where\'sYourWaterDude";
         this.inventory_list.visible = true;
         this.update_profile_slots_count(2,1);
         this.show_victory_screen();
         setTimeout(this.test_victory_screenData,1000);
      }
      
      protected function test_squad_messsage() : void
      {
         trace("test_squad_messsage");
         this.squadList.visible = true;
         this.set_squad_commander_mode(false);
         this.set_squad_player(0,"leha",22,true);
         this.set_squad_player(1,"leha2",22,false);
         this.set_squad_player(2,"leha3",22,false);
         this.set_squad_player_type(0,6);
         this.set_squad_player_type(1,7);
         this.set_squad_player_type(2,8);
      }
      
      protected function test_squad_messsage2() : void
      {
         this.set_squad_player(0,"leha4",22,true);
         this.set_squad_player(1,"leha5",22,false);
         this.set_squad_player(2,"leha6",22,false);
      }
      
      protected function test_squad_messsage3() : void
      {
         this.set_squad_player(2,"mexanikyu",22,false);
      }
      
      protected function test_someMessage() : void
      {
         trace("test_someMessage");
         var _loc1_:Object = {
            "faction_id":1,
            "quest_icon":0,
            "quest_label":"ex1TraQuestRRR",
            "text":"1Sil\'veple la mue de cfd\nsfsdf sdf sdfsd fsdf sdf sdf sdf sdf sdf sdf suartassone\n  vi sonne juperne \nel cracasson sinme fur majleminto.",
            "reward":[{
               "type":0,
               "amount":6500
            },{
               "type":1,
               "amount":50,
               "param":1
            },{
               "type":2,
               "amount":50,
               "param":2
            }],
            "tasks":[{
               "text":"*KILL asdsadasdasdasdasd asd asdsa dsa dasdas dasdas das dasd asd asd asd asd asd as",
               "hint_text":"ARE YOU STUPID? KILL THE FUCKING BILL",
               "progress":0,
               "amount":2
            },{
               "text":"*KILL asdsadasdasdasdasd asd asdsa dsa dasdas dasdas das dasd asd asd asd asd asd as",
               "hint_text":"ARE YOU STUPID? KILL THE FUCKING BILL",
               "progress":0,
               "amount":2
            }],
            "info":"WarningText",
            "status":2
         };
         this.show_system_message(55,"quest_message",_loc1_,true);
      }
      
      protected function onMouseStageClick(param1:Event) : void
      {
         var _loc2_:Object = null;
         var _loc3_:DisplayObject = null;
         if(this.inventory_list.visible == true)
         {
            if(param1.target != stage && param1.target != this.dragRegion)
            {
               _loc3_ = this.getItemTopParent(param1.target as DisplayObject);
               trace("topContainer",_loc3_,_loc3_ === this.player_profile,_loc3_ === this.inventory_list,_loc3_ === this.item_control);
               if(_loc3_ === this.inventory_list || _loc3_ === this.player_profile || _loc3_ === this.item_control)
               {
                  return;
               }
            }
            this.inventory_list.itemsTileList.selectedIndex = -1;
            _loc2_ = {
               "index":0,
               "source":"",
               "slotId":0,
               "slot":0,
               "condition_or_stack":0,
               "start_stack":0,
               "clip_size":0,
               "cost":0
            };
            this.player_profile.profileItems.clearSelection();
            this.inventory_list.setPrimaryItem(_loc2_);
         }
      }
      
      protected function getItemTopParent(param1:DisplayObject) : DisplayObject
      {
         var _loc2_:DisplayObject = param1;
         while(_loc2_)
         {
            if(_loc2_.parent == this || !_loc2_.parent || _loc2_.parent == stage)
            {
               return _loc2_;
            }
            _loc2_ = _loc2_.parent;
         }
         return _loc2_;
      }
      
      protected function test_important_messsage() : void
      {
         var _loc2_:Object = null;
         trace("test_important_messsage");
         var _loc1_:int = 0;
         while(_loc1_ < 8)
         {
            _loc2_ = new Object();
            _loc2_.id = 666;
            _loc2_.request = true;
            _loc2_.sender_name = "Vika";
            _loc2_.message_body = "Заявка в друзья";
            _loc2_.type = 0;
            this.add_important_message(_loc2_);
            _loc1_++;
         }
      }
      
      protected function test_important_messsage2() : void
      {
         this.remove_important_message(666);
      }
      
      protected function test_quest_messsage(param1:Event = null) : void
      {
         this.clear_quests();
         trace("test_quest_messsage");
         this.add_quest({
            "status":0,
            "faction_id":1,
            "quest_icon":0,
            "quest_label":"ex1TraQuestRRR",
            "text":"1Sil\'veple la mue de cuartassone vi sonne juperne \nel cracasson si\nnme fur majleminto.",
            "reward":[{
               "type":0,
               "amount":1800
            },{
               "type":1,
               "amount":140,
               "param":1
            },{
               "type":2,
               "amount":50,
               "param":2
            },{
               "type":3,
               "amount":50,
               "param":82
            }],
            "task":{
               "text":"Убить за бой 5 представителей бродяг",
               "hint_text":"ARE YOU STUPID? KILL \nTHE FUCKING BILL",
               "progress":0,
               "amount":2
            },
            "tasks":[{
               "text":"Вы должны быт одеты в экипировку Черного Рынка",
               "hint_text":"ARE YOU STUPID? KILL \nTHE FUCKING BILL",
               "progress":0,
               "amount":2
            }],
            "info":"WarningText",
            "time_limit":50
         });
         this.add_quest({
            "status":0,
            "faction_id":2,
            "quest_icon":1,
            "quest_label":"Охота за головами",
            "text":"Нельзя сказать, что бродяги наши злейшие враги. Но, время от времени, их нужно ставить на место. Лучше всего это сделать на наглядном примере.",
            "reward":[{
               "type":3,
               "amount":40,
               "param":68
            },{
               "type":1,
               "amount":40,
               "param":1
            },{
               "type":0,
               "amount":40
            },{
               "type":2,
               "amount":40,
               "param":2
            }],
            "task":{
               "text":"Убить за бой 5 представителей бродяг",
               "hint_text":"ARE YOU STUPID? KILL \nTHE FUCKING BILL",
               "progress":0,
               "amount":2
            },
            "tasks":[{
               "text":"Убить за бой 5 представителей бродяг",
               "hint_text":"ARE YOU STUPID? KILL \nTHE FUCKING BILL",
               "progress":0,
               "amount":2
            },{
               "text":"Вы должны быт одеты в экипировку Черного Рынка",
               "hint_text":"ARE YOU STUPID? KILL \nTHE FUCKING BILL",
               "progress":0,
               "amount":2
            }],
            "info":"WarningText",
            "time_limit":60 * 120
         });
         this.add_quest({
            "status":0,
            "faction_id":3,
            "quest_icon":2,
            "quest_label":"ex3TraQuestRRR",
            "text":"sinme fur majleminto.",
            "reward":[{
               "type":0,
               "amount":30
            },{
               "type":1,
               "amount":30,
               "param":1
            },{
               "type":2,
               "amount":30,
               "param":2
            },{
               "type":3,
               "amount":30,
               "param":50
            }],
            "task":{
               "text":"*KILL BILL3",
               "hint_text":"ARE YOU STUPID? KILL THE FUCKING BILL",
               "progress":0,
               "amount":1
            },
            "tasks":[{
               "text":"*aaaa bbbb fg df dfg dfg dfg fdg fdg dfg fg dfg dfgdf gd dfg dfgdf gdfg dfg dfg dfg d121 123 12312312",
               "hint_text":"ARE YOU STUPID? KILL \nTHE FUCKING BILL",
               "progress":0,
               "amount":2
            },{
               "text":"*vvvvv",
               "hint_text":"ARE YOU STUPID? KILL \nTHE FUCKING BILL",
               "progress":0,
               "amount":2
            }],
            "info":"WarningText",
            "time_limit":15
         });
         this.add_quest({
            "status":0,
            "faction_id":3,
            "quest_icon":3,
            "quest_label":"ex4TraQuestRRR%%%",
            "text":"4Sil\'veple la mue de cuartassone vi sonne juperne el cracasson sinme fur majleminto.",
            "reward":[{
               "type":0,
               "amount":20,
               "param":0
            },{
               "type":1,
               "amount":20,
               "param":2
            },{
               "type":3,
               "amount":20,
               "param":65
            },{
               "type":2,
               "amount":20,
               "param":2
            }],
            "task":{
               "text":"*KILL BILL4",
               "hint_text":"ARE YOU STUPID? KILL THE FUCKING BILL",
               "progress":0,
               "amount":1
            },
            "tasks":[{
               "text":"*KILL SRERE",
               "hint_text":"ARE YOU STUPID? KILL \nTHE FUCKING BILL",
               "progress":0,
               "amount":2
            }],
            "info":"WarningText",
            "time_limit":20
         });
         this.add_quest({
            "status":0,
            "faction_id":3,
            "quest_icon":4,
            "quest_label":"ex5TraQuestRRR",
            "text":"5Sil\'veple la mue de cuartassone vi sonne juperne el cracasson sinme fur majleminto.",
            "reward":[{
               "type":0,
               "amount":10
            },{
               "type":1,
               "amount":10,
               "param":2
            },{
               "type":2,
               "amount":10,
               "param":2
            },{
               "type":0,
               "amount":10,
               "param":66
            }],
            "task":{
               "text":"*KILL BILL5",
               "hint_text":"ARE YOU STUPID? KILL THE FUCKING BILL",
               "progress":0,
               "amount":1
            },
            "tasks":[{
               "text":"*KILL BILL5",
               "hint_text":"ARE YOU STUPID? KILL \nTHE FUCKING BILL",
               "progress":0,
               "amount":2
            }],
            "info":"WarningText",
            "time_limit":30
         });
         this.add_quest({
            "status":1,
            "faction_id":2,
            "quest_icon":4,
            "quest_label":"ex5TraQuestRRR",
            "text":"5Sil\'veple la mue de cuartassone vi sonne juperne el cracasson sinme fur majleminto.",
            "reward":[{
               "type":0,
               "amount":10
            },{
               "type":1,
               "amount":10,
               "param":2
            },{
               "type":2,
               "amount":10,
               "param":2
            },{
               "type":0,
               "amount":10,
               "param":66
            }],
            "task":{
               "text":"*KILL BILL5",
               "hint_text":"ARE YOU STUPID? KILL THE FUCKING BILL",
               "progress":0,
               "amount":1
            },
            "tasks":[{
               "text":"*KILL BILL5",
               "hint_text":"ARE YOU STUPID? KILL \nTHE FUCKING BILL",
               "progress":0,
               "amount":2
            }],
            "info":"WarningText",
            "time_limit":30
         });
      }
      
      protected function test_chat_messsage_add(param1:Event = null) : void
      {
         this.add_chat_message({
            "type":1,
            "text":"FFF fg dfg dfg d dfgfd g dfg44xx" + this.messageIndex,
            "name":"Sender"
         });
         ++this.messageIndex;
         if(this.messageIndex < 8)
         {
            setTimeout(this.test_chat_messsage_add,1000);
         }
      }
      
      protected function test_chat_messsage_second(param1:Event = null) : void
      {
         var _loc2_:int = 4;
         this.add_tab({
            "id":_loc2_ + 900,
            "name":"newOne" + _loc2_,
            "channel_to_send":5,
            "closable":false,
            "channels":[5,6,7]
         });
      }
      
      protected function test_chat_messsage(param1:Event = null) : void
      {
         var _loc2_:uint = 0;
         while(_loc2_ < 3)
         {
            this.add_tab({
               "id":900,
               "name":"EDFREER_GGF" + _loc2_,
               "channel_to_send":5,
               "closable":(_loc2_ == 2 ? false : true),
               "channels":[5,6,7]
            });
            _loc2_++;
         }
      }
      
      public function set_active_faction(param1:uint, param2:String) : void
      {
         this.statusPanel.active_faction = param1;
         this.statusPanel.active_faction_name = param2;
      }
      
      public function set_char_stats(param1:Array) : void
      {
         this.charWindow.set_char_stats(param1);
      }
      
      public function set_autobuy(param1:Boolean) : void
      {
         this.player_profile.checkbox_autobuy.selected = param1;
      }
      
      public function try_buy_item(param1:uint, param2:uint, param3:uint, param4:uint, param5:uint, param6:int, param7:uint, param8:int = -1) : Boolean
      {
         var _loc11_:IconContainer = null;
         trace("Try_to_Buy_pr:" + param1 + " uid:" + param3 + " src:" + param4 + " tgt:" + param5 + " cnt:" + param6 + " price:" + param7);
         var _loc9_:Object = new Object();
         var _loc10_:Object = this._itemDescriptor.getItemDescription(param3);
         if(param6 != -1)
         {
            _loc9_.count = 1;
         }
         else
         {
            _loc9_.count = int(PlayerInfo.genericMoney / param7);
         }
         _loc9_.price = param7;
         _loc9_.seller = param8 != -1 ? param8 : this.shop_list.getItemSeller(param3);
         _loc9_.faction = _loc9_.seller;
         _loc9_.sellers = _loc10_.sellers;
         _loc9_.uid = param3;
         _loc9_.name = _loc10_.name;
         _loc9_.is_stack = _loc10_.is_stack;
         _loc9_.weight = _loc10_.weight;
         if(_loc10_.clip_size)
         {
            _loc9_.clip_size = _loc10_.clip_size;
         }
         _loc9_.quick_slot_item_size = _loc10_.quick_slot_item_size;
         _loc9_.currentCount = this.inventory_list.getItemCount(param3);
         if(FiltersWindow.getCategory(_loc10_.category) == 1)
         {
            _loc11_ = IconContainer.getInstance("equipment");
         }
         else if(FiltersWindow.getCategory(_loc10_.category) == 2)
         {
            _loc11_ = IconContainer.getInstance("weapons");
         }
         else
         {
            _loc11_ = IconContainer.getInstance("consumables");
         }
         var _loc12_:Sprite = _loc11_.getIcon(_loc10_.icon);
         _loc9_.icon = _loc12_;
         _loc9_.sourceSlot = param4;
         _loc9_.targetSlot = param5;
         if(param5 != 100)
         {
            _loc9_.onYes = this.relocate_to_paperdoll;
         }
         trace("try_buy_info::",_loc10_.is_stack,_loc10_.name,this.inventory_list.hasItem(param3));
         if(!_loc10_.is_stack && this.inventory_list.hasItem(param3))
         {
            _loc9_.text = LocalizationData.getName("already_in_inventory");
            _loc9_.onYes = this.show_buy_message;
            Message.showMessage(33,"apply",_loc9_);
         }
         else
         {
            Message.showMessage(1,"ask",_loc9_,true);
         }
         return true;
      }
      
      private function relocate_to_paperdoll(param1:Object = null) : void
      {
         trace("valueIs");
         var _loc2_:uint = uint(param1.id);
         var _loc3_:uint = this.player_profile.profileId;
         var _loc4_:uint = uint(param1.uid);
         var _loc5_:uint = uint(param1.sourceSlot);
         var _loc6_:uint = uint(param1.targetSlot);
         var _loc7_:uint = uint(param1.count);
         var _loc8_:uint = uint(param1.seller);
         trace("relocate_to_paperdoll::",_loc3_,_loc2_,_loc4_,_loc5_,_loc6_,_loc7_,"faction",_loc8_);
         var _loc9_:Object = {
            "profile":_loc3_,
            "id":_loc2_,
            "dict_id":_loc4_,
            "sourceSlot":_loc5_,
            "targetSlot":_loc6_,
            "count":_loc7_,
            "faction_id":_loc8_
         };
         var _loc10_:Array = [_loc9_];
         this.player_profile._relocateFunction(_loc10_);
      }
      
      private function show_buy_message(param1:Object) : void
      {
         if(param1.targetSlot != 100)
         {
            param1.onYes = this.relocate_to_paperdoll;
         }
         Message.showMessage(1,"ask",param1,true);
      }
      
      public function set_item_props_min_max_values(param1:Array) : void
      {
         ItemCompare.setItemsMaxValues(param1);
      }
      
      public function set_localization_data(param1:Object) : void
      {
         LocalizationData.setData(param1);
      }
      
      public function is_typing() : Boolean
      {
         return stage.focus is TextField && (stage.focus as TextField).type == TextFieldType.INPUT;
      }
      
      public function get_mouse_over() : Boolean
      {
         var _loc1_:* = Extensions.getTopMostEntity(mouseX * scaleX,mouseY * scaleY,true);
         if(Boolean(_loc1_) && !(_loc1_ is DragRegion))
         {
            return true;
         }
         return false;
      }
      
      public function set_profile_cost(param1:uint, param2:uint = 0) : void
      {
         this.statusPanel.setProfileCost(param1,param2);
      }
      
      public function set_player_region(param1:uint, param2:uint, param3:uint, param4:uint) : void
      {
         param1 /= scaleFactor;
         param2 /= scaleFactor;
         param3 /= scaleFactor;
         param4 /= scaleFactor;
         this.dragRegion.x = param1;
         this.dragRegion.y = param2;
         this.dragRegion.scaleX = (param3 - param1) / 350;
         this.dragRegion.scaleY = (param4 - param2) / 450;
      }
      
      public function set_items_compatibility(param1:Array) : void
      {
         this.player_profile.profileItems.setItemsCompatibility(param1);
      }
      
      public function set_profile_slots_restrictions(param1:Array) : void
      {
         this.player_profile.profileItems.setSlotsRestrictions(param1);
      }
      
      public function setup_player_profiles(param1:Array) : void
      {
         this.player_profile.setupProfiles(param1);
      }
      
      public function fill_player_profile_items(param1:Object) : void
      {
         this.player_profile.fillProfileItems(param1);
      }
      
      public function fill_player_data(param1:Object) : void
      {
         this.player_profile.fillPlayerData(param1);
      }
      
      public function update_profile_slots_count(param1:uint, param2:uint) : void
      {
         trace("update_profile_slots_count::",param1,param2);
         this.player_profile.updateSlots(param1,param2);
      }
      
      public function update_player_items_weight(param1:Number, param2:Number) : void
      {
         this.player_profile.updateWeight(param1,param2);
      }
      
      public function set_minimum_ammo(param1:uint, param2:uint) : void
      {
         this.player_profile.profileItems.setMinimumAmmo(param1,param2);
      }
      
      public function set_ammo_bags_count(param1:uint) : void
      {
         this.player_profile.updateAmmoBags(param1);
      }
      
      public function set_quick_slot_size(param1:uint) : void
      {
         this.player_profile.updatePocketSize(param1);
         this.item_control.item_stepper.available = param1;
      }
      
      public function fill_auto_buy_items(param1:Array) : void
      {
         this.player_profile.fillAutoBuyItems(param1);
      }
      
      public function setPlayerInfo(param1:Object) : void
      {
         PlayerInfo.nickname = param1.nickname;
         PlayerInfo.genericMoney = param1.generic_money;
         PlayerInfo.premiumMoney = param1.premium_money;
         this.statusPanel.setMoneyData(param1.generic_money,param1.premium_money);
         this.statusPanel.setPlayerName(param1.nickname);
         this.shop_list.onPlayerMoneyUpdate();
      }
      
      public function apply_char_stats(param1:Array) : void
      {
         this.charWindow.apply_char_stats(param1);
      }
      
      public function name_change_answer(param1:Boolean, param2:String) : void
      {
      }
      
      public function setup_shop_items(param1:Array) : void
      {
         this.shop_list.setupShopItems(param1);
      }
      
      public function setup_level_data(param1:Array) : void
      {
         this.shop_list.setupLevelData(param1);
      }
      
      public function setup_shop_data(param1:uint, param2:Array, param3:uint, param4:String, param5:uint) : void
      {
         this.shop_list.setupShopDataLevel(param1,param2,param3,param4,param5);
      }
      
      public function setup_player_progress(param1:uint, param2:uint, param3:uint, param4:String = "") : void
      {
         this.shop_list.setPlayerProgress(param1,param2,param3,param4);
      }
      
      public function show_sync() : void
      {
         var _loc1_:MovieClip = new BackBlack();
         this._top_container.addChild(_loc1_);
         _loc1_.width = stage.stageWidth;
         _loc1_.height = stage.stageHeight;
         var _loc2_:Sprite = new SrvSyncClip();
         _loc2_.name = "sync";
         _loc1_.name = "backblack";
         _loc2_.x = stage.stageWidth / 2 - _loc2_.width / 2 + 30;
         _loc2_.y = stage.stageHeight / 2 - _loc2_.height / 2;
         this._top_container.addChild(_loc2_);
      }
      
      public function close_sync() : void
      {
         var _loc1_:MovieClip = this._top_container.getChildByName("backblack") as MovieClip;
         this._top_container.removeChild(_loc1_);
         var _loc2_:SrvSyncClip = this._top_container.getChildByName("sync") as SrvSyncClip;
         this._top_container.removeChild(_loc2_);
         _loc2_.clean();
      }
      
      public function set_player_level(param1:uint) : void
      {
         this.statusPanel.player_level = param1;
      }
      
      public function has_active_window() : Boolean
      {
         return MainScene.activeWindow != null || Message.isAnyMessage() != -1 || MainScene.activePop != null || stage.focus is TextField;
      }
      
      public function close_active_window() : void
      {
         if(stage.focus is TextField)
         {
            stage.focus = stage.focus.parent;
            return;
         }
         if(Message.isAnyMessage() != -1)
         {
            Message.close(Message.isAnyMessage());
         }
         else if(Boolean(MainScene.activePop) && Boolean(MainScene.activePop.closePopup))
         {
            MainScene.activePop.closePopup();
         }
         else if(Boolean(MainScene.activeWindow) && Boolean(MainScene.activeWindow.closeWindow))
         {
            MainScene.activeWindow.closeWindow();
         }
      }
      
      public function show_character_toggle() : void
      {
         if(!this.charWindow.visible)
         {
            this.topMenu.tabPage.selectedIndex = 0;
         }
         else
         {
            this.topMenu.tabPage.selectedIndex = -1;
         }
      }
      
      public function show_friends_toggle() : void
      {
         trace("show_friends_toggle");
         this.friendsMenu.visible = !this.friendsMenu.visible;
         this.bottom_panel.btn_friends.selected = this.friendsMenu.visible;
      }
      
      public function show_shop_toggle() : void
      {
         if(!this.inventory_list.visible || this.inventory_list.visible && this.inventory_list.mainTabBar.selectedIndex != 0)
         {
            this.inventory_list.mainTabBar.selectedIndex = 0;
            this.topMenu.tabPage.selectedIndex = 1;
         }
         else
         {
            this.topMenu.tabPage.selectedIndex = -1;
         }
      }
      
      public function show_inventory_toggle() : void
      {
         if(!this.inventory_list.visible || this.inventory_list.visible && this.inventory_list.mainTabBar.selectedIndex != 1)
         {
            if(this.topMenu.inventoryLocked())
            {
               return;
            }
            this.inventory_list.mainTabBar.selectedIndex = 1;
            this.topMenu.tabPage.selectedIndex = 1;
         }
         else
         {
            this.topMenu.tabPage.selectedIndex = -1;
         }
      }
      
      public function show_quests_toggle() : void
      {
         if(!this.questWindow.visible)
         {
            this.topMenu.tabPage.selectedIndex = 2;
         }
         else
         {
            this.topMenu.tabPage.selectedIndex = -1;
         }
      }
      
      public function set_drop_items_properties(param1:Array, param2:uint) : void
      {
         this.victory_screen.setDropUnlockPositions(param1,param2);
      }
      
      public function fill_victory_screen(param1:Object) : void
      {
         var _loc2_:uint = 0;
         var _loc3_:Object = null;
         if(param1.items_drop)
         {
            trace("fill_victory_screen::",param1.items_drop);
            _loc2_ = 0;
            while(_loc2_ < param1.items_drop.length)
            {
               _loc3_ = this.inventory_list.create_item(param1.items_drop[_loc2_].dict_id);
               _loc3_.condition_or_stack = param1.items_drop[_loc2_].condition_or_stack;
               this.inventory_list.fillModifiersDescription(_loc3_);
               _loc3_.name = _loc3_.name + "\n" + _loc3_.modifiersHint;
               param1.items_drop[_loc2_] = _loc3_;
               _loc2_++;
            }
         }
         this.victory_screen.setData(param1);
      }
      
      public function fill_victory_screen_player(param1:Object) : void
      {
         var _loc2_:Object = null;
         if(param1.weapon1_dict_id != undefined)
         {
            _loc2_ = this.inventory_list.create_item(param1.weapon1_dict_id);
            param1.weapon1_data = _loc2_;
         }
         else
         {
            param1.weapon1_data = null;
         }
         if(param1.weapon2_dict_id != undefined)
         {
            _loc2_ = this.inventory_list.create_item(param1.weapon2_dict_id);
            param1.weapon2_data = _loc2_;
         }
         else
         {
            param1.weapon2_data = null;
         }
         this.victory_screen.setPlayerData(param1);
      }
      
      public function show_victory_screen() : void
      {
         dispatchEvent(new MouseEvent(MouseEvent.MOUSE_UP,true));
         trace("_top_container::this");
         this._top_container.visible = false;
         addChild(this._back_back);
         this._back_back.width = LobbyMenu.stageWidth;
         this._back_back.height = LobbyMenu.stageHeight;
         addChild(this.victory_screen);
         trace("Lobby::show_victory_screen");
         stage.focus = this.victory_screen;
         FocusManager.setModalClip(this.victory_screen);
         this.victory_screen.visible = true;
         this.victory_screen.addEventListener(Event.REMOVED_FROM_STAGE,this.onVsRemoved);
         this.victory_screen["prepare"]();
         MainScene.layout.reflow();
         this.topMenu.tabPage.addEventListener(IndexEvent.INDEX_CHANGE,this.closeVS);
      }
      
      private function closeVS(param1:IndexEvent) : void
      {
         this.victory_screen.closeWindow();
      }
      
      public function set_disk_query(param1:uint) : void
      {
         this.statusPanel.query = param1;
      }
      
      public function show_disk_query(param1:Boolean) : void
      {
         this.statusPanel.show_query = param1;
      }
      
      public function set_ping(param1:uint) : void
      {
         this.statusPanel.ping = param1;
      }
      
      public function set_fps(param1:uint) : void
      {
         if(this._last_fps == param1)
         {
            return;
         }
         this._last_fps = param1;
         this.statusPanel.fps = param1;
      }
      
      public function set_players_online(param1:uint) : void
      {
         this.statusPanel.players = param1;
      }
      
      public function set_games_online(param1:uint) : void
      {
         this.statusPanel.games = param1;
      }
      
      public function set_friends_info(param1:Object) : void
      {
         this.statusPanel.setFriendsData(param1);
      }
      
      public function set_account_info(param1:Array) : void
      {
         this.statusPanel.setAccountInfo(param1);
      }
      
      public function set_status_info(param1:String) : void
      {
         this.statusPanel.setStatusInfo(param1);
      }
      
      public function set_status_message(param1:String, param2:Boolean = false) : void
      {
         this.statusPanel.setStatusMessage(param1,param2);
      }
      
      public function lock_play_button(param1:Boolean) : void
      {
         this.statusPanel.playBtn.enabled = param1;
         if(param1 == true)
         {
            this.topMenu.lockInventory(false);
         }
      }
      
      public function set_add_profile_button_enabled(param1:Boolean) : void
      {
         this.statusPanel.profiles_container.profiles_selector.setCreateEnabled(param1);
      }
      
      public function set_add_profile_button_hint(param1:String) : void
      {
         this.statusPanel.profiles_container.profiles_selector.setCreateButtonHint(param1);
      }
      
      public function update_profile_experience(param1:uint, param2:uint, param3:uint) : void
      {
         this.statusPanel.profiles_container.profiles_selector.updateProfile(param1,param2,param3);
      }
      
      public function add_report(param1:Object) : void
      {
         this._reports.push(param1);
      }
      
      public function remove_report(param1:uint) : void
      {
         var _loc2_:uint = 0;
         while(_loc2_ < this._reports.length)
         {
            if(this._reports[_loc2_].id == param1)
            {
               this._reports.splice(_loc2_,1);
               break;
            }
            _loc2_++;
         }
      }
      
      public function add_important_message(param1:Object) : void
      {
         var _loc2_:String = null;
         trace("addImportantmessage",param1);
         for(_loc2_ in param1)
         {
            trace(_loc2_ + ":" + param1[_loc2_]);
         }
         ExternalInterface.call("sound_play",6);
         param1.run = true;
         param1.request = true;
         param1.name = param1.sender_name;
         if(param1.type == 0 || param1.type == undefined)
         {
            this._friendInvites.unshift(param1);
            param1.status = 4;
            param1.status_text = param1.message_body;
            this.friendsMenu.setInvites(this._friendInvites);
            this.bottom_panel.btn_friends.invites = this._friendInvites.length;
         }
         else if(param1.type == 2)
         {
            param1.text = param1.message_body;
            param1.label = "«" + GangShop.getSellerName(param1.faction_id) + "»";
            ++this._messageIndex;
            Message.showMessage(100 + this._messageIndex,"message_unlock",param1,true);
         }
         else
         {
            param1.text = param1.message_body;
            this.bottom_panel.addIvite(param1);
         }
      }
      
      public function remove_important_message(param1:uint) : void
      {
         var _loc2_:int = -1;
         var _loc3_:uint = 0;
         while(_loc3_ < this._friendInvites.length)
         {
            if(this._friendInvites[_loc3_].id == param1)
            {
               _loc2_ = int(this._friendInvites[_loc3_].type);
               this._friendInvites.splice(_loc3_,1);
               break;
            }
            _loc3_++;
         }
         trace("remove_important_message",param1,_loc2_);
         if(_loc2_ == 0)
         {
            this.friendsMenu.setInvites(this._friendInvites);
            this.bottom_panel.btn_friends.invites = this._friendInvites.length;
         }
         else
         {
            this.bottom_panel.removeInvite(param1);
         }
      }
      
      public function fill_players_search(param1:Array) : void
      {
         trace("fill_players_search::",param1.length,this._playerRequestTarget);
         this._playerRequestTarget.fillFoundPlayers(param1);
      }
      
      public function set_ignored_list(param1:Array) : void
      {
         this.friendsMenu.setPlayers(param1,false);
      }
      
      public function set_friends_list(param1:Array) : void
      {
         this.chat.setPlayers(param1);
         this.friendsMenu.setPlayers(param1);
         this.bottom_panel.btn_friends.label = String(this.friendsMenu.getPlayersOnline());
      }
      
      public function set_achievements(param1:Array) : void
      {
         this.charWindow.setAchievements(param1);
      }
      
      public function create_perk_trees(param1:Array) : void
      {
         this.charWindow.createPerkTrees(param1);
      }
      
      public function create_perk_tree(param1:Object) : void
      {
         this.charWindow.createPerkTree(param1);
      }
      
      public function set_faction_bonus(param1:Array) : void
      {
         this.shop_list.setFactionBonus(param1);
      }
      
      public function fill_char_info(param1:Object) : void
      {
         var _loc2_:int = param1.experience_next_level == 0 || param1.experience_next_level == undefined ? int(param1.experience_current) : int(param1.experience_next_level);
         trace("fill_char_info",param1.experience_current,param1.experience_next_level,_loc2_);
         this.statusPanel.player_progress = 100 * (param1.experience_current / _loc2_);
         this.statusPanel.progress_hint = String(param1.experience_current) + "/" + String(_loc2_);
         this.set_player_level(param1.points_unlocked);
         this.charWindow.setData(param1);
      }
      
      public function set_reroll_cost(param1:uint) : void
      {
         this.charWindow.reroll_cost = param1;
      }
      
      public function show_quest_selector(param1:Array) : void
      {
         Message.showMessage(123,"quest_selector",param1);
      }
      
      public function add_quest(param1:Object) : void
      {
         trace("LOBBY::add_quest");
         this.questWindow.addQuest(param1);
      }
      
      public function update_quest(param1:Object) : void
      {
         this.questWindow.updateQuest(param1);
      }
      
      public function remove_quest(param1:uint) : void
      {
         this.questWindow.removeQuest(param1);
      }
      
      public function clear_quests() : void
      {
         trace("LOBBY::clear_quests");
         this.questWindow.clearQuests();
      }
      
      public function ranking_set_data(param1:Array) : void
      {
         this.ranking.fillPlayers(param1);
      }
      
      public function ranking_set_player(param1:Object) : void
      {
         this.ranking.player_data = param1;
      }
      
      public function ranking_set_players_total_count(param1:uint) : void
      {
         this.ranking.totalPlayers = param1;
      }
      
      public function start_message(param1:String, param2:uint = 100) : void
      {
         this._lasm = param1;
         if(this._tm != -1)
         {
            clearTimeout(this._tm);
         }
         this._tm = setTimeout(this.actualInput,param2);
      }
      
      public function active_tab_id() : uint
      {
         return this.chat.activeTabId();
      }
      
      public function show_chat(param1:Boolean) : void
      {
         this.chat.visible = param1;
      }
      
      public function set_mode(param1:uint) : void
      {
         this.chat.setMode(param1);
      }
      
      public function finish_typing_message() : void
      {
         this.chat.submitText();
      }
      
      public function focus_tab(param1:uint) : void
      {
         this.chat.focusTab(param1);
      }
      
      public function add_chat_message(param1:Object = null) : void
      {
         if(param1)
         {
            this.chat.got_message(param1);
         }
      }
      
      public function clear_channel(param1:uint) : void
      {
         this.chat.clearChannel(param1);
      }
      
      public function set_local_player(param1:String) : void
      {
         this.chat.setLocalPlayer(param1);
      }
      
      public function add_tab(param1:Object) : void
      {
         trace("chat_add_tab",param1.id);
         this.chat.addTab(param1);
         this.bottom_panel.addTab(param1);
      }
      
      public function remove_tab(param1:uint) : void
      {
         trace("removeTabAA");
         this.chat.removeTab(param1);
         this.bottom_panel.removeTab(param1);
      }
      
      public function set_channels(param1:Array) : void
      {
         this.chat.setData(param1);
      }
      
      public function focus_chat(param1:Boolean) : void
      {
         if(this.chat.visible)
         {
            this.chat.ingnoreFoucOut();
            this.chat.tabChildren = param1;
            if(param1)
            {
               stage.focus = this.chat.text_inpput.textField;
            }
            else
            {
               stage.focus = null;
            }
         }
      }
      
      public function next_tab() : void
      {
         if(this.bottom_panel.tabsBar.selectedIndex == this.bottom_panel.tabsBar.dataProvider.length - 1)
         {
            this.bottom_panel.tabsBar.selectedIndex = 0;
         }
         else
         {
            this.bottom_panel.tabsBar.selectedIndex += 1;
         }
      }
      
      public function previous_tab() : void
      {
         if(this.bottom_panel.tabsBar.selectedIndex == 0)
         {
            this.bottom_panel.tabsBar.selectedIndex = this.bottom_panel.tabsBar.dataProvider.length - 1;
         }
         else
         {
            --this.bottom_panel.tabsBar.selectedIndex;
         }
      }
      
      public function set_mm_sync_state(param1:String, param2:uint = 0) : void
      {
         this.statusPanel.lobbyGameSearch.sync_text = param1;
         if(param2 == 1)
         {
            this.statusPanel.lobbyGameSearch.btnLeave.visible = true;
            this.statusPanel.lobbyGameSearch.btnLeave.enabled = true;
            this.statusPanel.lobbyGameSearch.btnLeave.mouseEnabled = true;
         }
         else
         {
            this.topMenu.lockInventory(true);
            this.dragRegion.mouseEnabled = false;
            stage.dispatchEvent(new MouseEvent(MouseEvent.MOUSE_UP));
         }
      }
      
      public function set_mm_current_time(param1:String) : void
      {
         this.statusPanel.lobbyGameSearch.currentTime = param1;
      }
      
      public function set_mm_average_time(param1:String) : void
      {
         this.statusPanel.lobbyGameSearch.averageTime = param1;
      }
      
      public function set_mm_place(param1:uint = 0, param2:uint = 0) : void
      {
         this.statusPanel.lobbyGameSearch.setPlace(param1,param2);
      }
      
      public function set_loading_level(param1:uint) : void
      {
         this.lobbyGameLoad.visible = true;
         addChild(this.chat);
         trace("_top_container::this");
         this._top_container.visible = false;
         stage.addChild(this.lobbyGameLoad);
         stage.focus = null;
         var _loc2_:Class = this._load_images[param1];
         this.lobbyGameLoad.backgroundImage(_loc2_);
         this.close_active_window();
         dispatchEvent(new MouseEvent(MouseEvent.MOUSE_UP,true));
      }
      
      public function switch_mm_to_loading() : void
      {
         this.set_loading_level(0);
      }
      
      public function show_match_making(param1:Boolean) : void
      {
         trace("show_match_making");
         this.statusPanel.show_match_making(param1);
         this.lobbyGameLoad.clearPlayers();
         if(!param1)
         {
            if(this.lobbyGameLoad.visible)
            {
               this.lobbyGameLoad.visible = false;
            }
            if(!this.victory_screen.parent || !this.victory_screen.visible)
            {
               trace("_top_container::stage");
               this._top_container.visible = true;
            }
            this.dragRegion.mouseEnabled = true;
            this.topMenu.lockInventory(false);
         }
      }
      
      public function set_mm_percent(param1:uint) : void
      {
         this.lobbyGameLoad.loading.set_percent(param1);
      }
      
      public function set_mm_progress(param1:uint, param2:uint) : void
      {
         this.lobbyGameLoad.loading.set_progress(param1,param2);
      }
      
      public function switch_mm_to_def() : void
      {
         this.lobbyGameLoad.visible = false;
      }
      
      public function set_mm_level(param1:String) : void
      {
         this.lobbyGameLoad.level = param1;
      }
      
      public function set_mm_players(param1:Object) : void
      {
         this.lobbyGameLoad.setData(param1);
      }
      
      public function set_mm_status(param1:String) : void
      {
         this.lobbyGameLoad.status = param1;
      }
      
      public function add_mm_player(param1:Object, param2:uint) : void
      {
         if(param1.name == PlayerInfo.nickname)
         {
            param1.is_local = true;
         }
         this.lobbyGameLoad.addPlayer(param1,param2);
      }
      
      public function remove_mm_player(param1:String) : void
      {
         this.lobbyGameLoad.removePlayer(param1);
      }
      
      public function apply_mm_players() : void
      {
         this.lobbyGameLoad.updateContent();
      }
      
      public function show_system_message(param1:Number, param2:String, param3:Object, param4:Boolean = true) : void
      {
         if(param2 == "quest_message")
         {
            this.questWindow.fillRewardItems(param3);
         }
         Message.showMessage(param1,param2,param3,param4);
      }
      
      public function close_system_message(param1:uint) : void
      {
         Message.close(param1);
      }
      
      private function onPaperDollItemRollOut(param1:ListEvent) : void
      {
         this.inventory_list.item_compare.setSecondaryWeapon(null);
      }
      
      private function onPaperDollItemRollOver(param1:ListEvent) : void
      {
         this.inventory_list.item_compare.setSecondaryWeapon(param1.itemData);
      }
      
      private function onPaperDollItemClick(param1:ListEvent) : void
      {
         trace("onPaperDollItemClick",param1.itemRenderer);
         if(!param1.itemRenderer)
         {
            return;
         }
         this.inventory_list.itemsTileList.selectedIndex = -1;
         var _loc2_:PaperDollSlot = param1.itemRenderer as PaperDollSlot;
         var _loc3_:Object = param1.itemData;
         trace("onPaperDollItemClickInfo::",_loc3_,_loc2_ ? _loc2_.index : "noPdSlot");
         if(!_loc3_ && _loc2_.index > 12)
         {
            _loc3_ = {
               "index":_loc2_.index,
               "source":"paperdoll",
               "slotId":_loc2_.index,
               "slot":_loc2_.index,
               "condition_or_stack":0,
               "start_stack":0,
               "clip_size":0,
               "cost":1
            };
         }
         var _loc4_:Object = AmmoShareLite.getInstance().getSlotData(_loc2_.index);
         trace("onPaperDollItemClickInfo2::",_loc4_ ? _loc4_.name : "noa",_loc2_.index);
         if(Boolean(_loc4_) && _loc2_.index > 12)
         {
            _loc4_.source = "paperdoll";
            _loc4_.slotId = _loc2_.index;
            _loc4_.index = _loc2_.index;
            this.inventory_list.setPrimaryItem(_loc4_);
         }
         else
         {
            this.inventory_list.setPrimaryItem(_loc3_);
         }
      }
      
      private function onCardCloseButton(param1:Event = null) : void
      {
         var _loc2_:Object = {
            "index":0,
            "source":"",
            "slotId":0,
            "slot":0,
            "condition_or_stack":0,
            "start_stack":0,
            "clip_size":0,
            "cost":0
         };
         this.player_profile.profileItems.clearSelection();
         this.inventory_list.setPrimaryItem(_loc2_);
      }
      
      private function setlayout() : void
      {
         trace("Stage_values_when_loaded",stage.stageHeight,stage.stageWidth);
         this.lobbyGameLoad.visible = false;
         this.victory_screen.layoutData = new LayoutData();
         this.victory_screen.layoutData.alignV = "center";
         this.victory_screen.layoutData.alignH = "center";
         this.victory_screen.layoutData.offsetV = 0;
         this.friendsMenu.layoutData = new LayoutData();
         this.friendsMenu.layoutData.alignV = "bottom";
         this.friendsMenu.layoutData.alignH = "left";
         this.friendsMenu.layoutData.offsetV = -55;
         this.friendsMenu.layoutData.offsetH = 10;
         this.squadList.layoutData = new LayoutData();
         this.squadList.layoutData.alignH = "left";
         this.squadList.layoutData.offsetH = -8;
         this.questList.layoutData = new LayoutData();
         this.questList.layoutData.alignH = "right";
         this.questList.layoutData.offsetH = 16;
         this.item_control.layoutData = new LayoutData();
         this.item_control.layoutData.alignH = "center";
         this.item_control.layoutData.offsetH = 0;
         this.player_profile.layoutData = new LayoutData();
         this.player_profile.layoutData.alignV = "bottom";
         this.player_profile.layoutData.alignH = "left";
         this.player_profile.layoutData.offsetV = 425;
         this.player_profile.layoutData.offsetH = 105;
         this.inventory_list.layoutData = new LayoutData();
         this.inventory_list.layoutData.alignV = "bottom";
         this.inventory_list.layoutData.alignH = "right";
         this.inventory_list.layoutData.offsetV = 390;
         this.inventory_list.layoutData.offsetH = -20;
         this.shop_list.layoutData = new LayoutData();
         this.charWindow.layoutData = new LayoutData();
         this.charWindow.layoutData.alignV = "center";
         this.charWindow.layoutData.alignH = "center";
         this.charWindow.layoutData.offsetV = 70;
         this.charWindow.layoutData.offsetH = 0;
         this.ranking.layoutData = new LayoutData();
         this.ranking.layoutData.alignV = "center";
         this.ranking.layoutData.alignH = "center";
         this.ranking.layoutData.offsetV = 0;
         this.ranking.layoutData.offsetH = 0;
         this.questWindow.layoutData = new LayoutData();
         this.questWindow.layoutData.alignV = "center";
         this.questWindow.layoutData.alignH = "center";
         this.questWindow.layoutData.offsetV = 60;
         this.questWindow.layoutData.offsetH = 0;
         this._layout = new Layout();
         this._layout.beforeReflow = this.updateRubberElements;
         this._layout.tiedToStageSize = true;
         MainScene.layout = this._layout;
         addChild(this._layout);
         this._layout.afterReflow = this.updateRubberElements;
      }
      
      private function clearType(param1:Event) : void
      {
         this._isWheeled = false;
         removeEventListener(Event.RENDER,this.clearType);
      }
      
      private function onMouseFnx(param1:MouseEvent) : void
      {
         var _loc5_:Point = null;
         if(!this._isWheeled)
         {
            addEventListener(Event.RENDER,this.clearType);
         }
         else
         {
            param1.stopImmediatePropagation();
         }
         trace("onMouseFnx",param1.delta,param1.bubbles,param1.eventPhase,param1.movementY,"rlt:",param1.relatedObject,"cr:",param1.currentTarget,"trg:",param1.target,this._isWheeled,"prnt:",param1.target ? param1.target.parent : "nt");
         this._isWheeled = true;
      }
      
      private function updateRubberElements() : void
      {
         var _loc1_:int = 0;
         if(LobbyMenu.stageWidth / LobbyMenu.stageHeight < 1.4)
         {
            trace("setBoxLayout",LobbyMenu.stageWidth / LobbyMenu.stageHeight);
            this.inventory_list.layoutData.alignV = "center";
            this.player_profile.layoutData.alignV = "center";
         }
         else
         {
            trace("setDefaultlayout",LobbyMenu.stageWidth / LobbyMenu.stageHeight);
            this.inventory_list.layoutData.alignV = "bottom";
            this.player_profile.layoutData.alignV = "bottom";
         }
         this._layout.reflow();
      }
      
      private function parseSpriteSheets() : void
      {
         var WeaponIcons:Class;
         var EquipmentIcons:Class;
         var ModifierIcons:Class;
         var ProfileIcons:Class;
         var TopPanelIcons:Class;
         var FactionIcons:Class;
         var FactionIconsBig:Class;
         var FactionItemIcons:Class;
         var FilersIcons:Class;
         var FilersOverIcons:Class;
         var get_bitmap:Function = function(param1:Class):BitmapData
         {
            var _loc2_:Bitmap = new param1();
            var _loc3_:BitmapData = new BitmapData(_loc2_.width,_loc2_.height,true,0);
            _loc3_.draw(_loc2_);
            _loc2_ = null;
            return _loc3_;
         };
         var AmmoIcons:Class = LobbyMenu_AmmoIcons;
         var bitmapData:BitmapData = get_bitmap(AmmoIcons);
         this._ammo_i = new IconContainer("consumables",171,83,bitmapData,true,48,0,8,false);
         bitmapData.dispose();
         WeaponIcons = LobbyMenu_WeaponIcons;
         bitmapData = get_bitmap(WeaponIcons);
         this._weapons_i = new IconContainer("weapons",171,83,bitmapData,true,38,0,8,false);
         bitmapData.dispose();
         EquipmentIcons = LobbyMenu_EquipmentIcons;
         bitmapData = get_bitmap(EquipmentIcons);
         this._equipment_i = new IconContainer("equipment",171,83,bitmapData,true,37,0,8,false);
         bitmapData.dispose();
         ModifierIcons = LobbyMenu_ModifierIcons;
         bitmapData = get_bitmap(ModifierIcons);
         this._modifiers_i = new IconContainer("modifiers",38,38,bitmapData,true,45,0,0,false);
         bitmapData.dispose();
         ProfileIcons = LobbyMenu_ProfileIcons;
         bitmapData = get_bitmap(ProfileIcons);
         this._iconContainer_profile = new IconContainer("profileIcons",64,58,bitmapData,true,5);
         bitmapData.dispose();
         TopPanelIcons = LobbyMenu_TopPanelIcons;
         bitmapData = get_bitmap(TopPanelIcons);
         new IconContainer("topIcons",91,91,bitmapData,false,0,2,2);
         bitmapData.dispose();
         FactionIcons = LobbyMenu_FactionIcons;
         bitmapData = get_bitmap(FactionIcons);
         new IconContainer("factionIcons",42,42,bitmapData,false,0,1,1);
         bitmapData.dispose();
         FactionIconsBig = LobbyMenu_FactionIconsBig;
         bitmapData = get_bitmap(FactionIconsBig);
         new IconContainer("factionIconsBig",66,66,bitmapData,false,0,2,2);
         bitmapData.dispose();
         FactionItemIcons = LobbyMenu_FactionItemIcons;
         bitmapData = get_bitmap(FactionItemIcons);
         new IconContainer("factionItemIcons",20,20,bitmapData,false);
         bitmapData.dispose();
         FilersIcons = LobbyMenu_FilersIcons;
         bitmapData = get_bitmap(FilersIcons);
         new IconContainer("filter_icons",26,26,bitmapData);
         bitmapData.dispose();
         FilersOverIcons = LobbyMenu_FilersOverIcons;
         bitmapData = get_bitmap(FilersOverIcons);
         new IconContainer("filter_over_icons",26,26,bitmapData);
         bitmapData.dispose();
      }
      
      private function onChangeCursor(param1:MouseCursorEvent) : void
      {
         var _loc2_:uint = 0;
         if(param1.cursor == "ibeam")
         {
            _loc2_ = 6;
         }
         else if(param1.cursor != "arrow")
         {
            _loc2_ = 2;
         }
         else
         {
            _loc2_ = 1;
         }
         trace("CHANGE_CURSOR_LOBBY:",param1.cursor,_loc2_);
         ExternalInterface.call("set_mouse_cursor",_loc2_);
      }
      
      private function onStageResize(param1:Event = null) : void
      {
         trace("new_stage_values",stage.stageHeight,stage.stageWidth,stage.stageWidth / stage.stageHeight);
         this.updateRubberElements();
         this._layout.beforeReflow = this.updateRubberElements;
         this._layout.afterReflow = this.updateRubberElements;
         this._time = 0;
         if(stage.stageWidth / stage.stageHeight < 1.85)
         {
            scaleFactor = stage.stageWidth / this._superWidth;
         }
         else
         {
            scaleFactor = stage.stageHeight / this._superHeight;
         }
         Message.setScaleFactor(scaleFactor);
         MainScene.scaleFactor = scaleFactor;
         scaleX = scaleFactor;
         scaleY = scaleFactor;
         trace("finalScaleFactor::",scaleFactor);
         this.statusPanel.onStageResize();
         this._layout.setScaleFactor(scaleFactor);
         trace("squadList.y = questList.y",this.squadList.y,this.questList.y);
      }
      
      private function showIM(param1:ListEvent = null) : void
      {
      }
      
      private function onVsRemoved(param1:Event) : void
      {
         this.topMenu.tabPage.removeEventListener(IndexEvent.INDEX_CHANGE,this.closeVS);
         this.victory_screen.removeEventListener(Event.REMOVED_FROM_STAGE,this.onVsRemoved);
         removeChild(this._back_back);
         FocusManager.setModalClip(null);
         MainScene.activeWindow = null;
         trace("_top_container::stage");
         this._top_container.visible = true;
      }
      
      private function onFrClose(param1:Event) : void
      {
         this.bottom_panel.btn_friends.selected = !this.bottom_panel.btn_friends.selected;
      }
      
      private function toggleFriends(param1:Event) : void
      {
         trace("toggleFriends::",param1.target);
         this.friendsMenu.visible = !this.friendsMenu.visible;
         setChildIndex(this.friendsMenu,numChildren - 1);
      }
      
      private function toggleInvites(param1:Event) : void
      {
      }
      
      private function toggleReports(param1:Event) : void
      {
      }
      
      private function updateButtonsLocal(param1:String) : void
      {
         this.bottom_panel.btn_friends.data = {"name":LocalizationData.getName("btn_friends")};
         this.bottom_panel.buttons_block.btn1.data = {"name":LocalizationData.getName("label_support")};
         this.bottom_panel.buttons_block.btn2.data = {"name":LocalizationData.getName("label_invites")};
         this.bottom_panel.buttons_block.btn3.data = {"name":LocalizationData.getName("label_reports")};
      }
      
      private function onKeyDownStage(param1:KeyboardEvent) : void
      {
         trace("KEY_DOWN_CODE_STAGE:",name,param1.keyCode,param1.target,param1.currentTarget,param1.isDefaultPrevented(),MainScene.isShift);
         if(param1.keyCode == 160)
         {
            MainScene.isShift = true;
         }
         else if(param1.keyCode == 27 && stage.focus is TextField && this.has_active_window())
         {
            trace("onKeyDownStage::close_active_window");
            this.close_active_window();
         }
      }
      
      private function onKeyUpStage(param1:KeyboardEvent) : void
      {
         if(param1.keyCode == 160)
         {
            MainScene.isShift = false;
         }
      }
      
      private function actualInput() : void
      {
         this.chat.srartMessage(this._lasm);
      }
   }
}

