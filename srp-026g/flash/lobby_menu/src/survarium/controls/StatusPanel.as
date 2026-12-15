package survarium.controls
{
   import com.greensock.TweenLite;
   import flash.display.DisplayObject;
   import flash.display.MovieClip;
   import flash.display.Sprite;
   import survarium.player.ReasonsTip;
   import flash.events.Event;
   import flash.events.MouseEvent;
   import flash.external.ExternalInterface;
   import flash.geom.ColorTransform;
   import flash.geom.Point;
   import flash.text.TextField;
   import flash.text.TextFieldAutoSize;
   import flash.text.TextFormat;
   import flash.utils.getTimer;
   import scaleform.clik.constants.ConstrainMode;
   import scaleform.clik.constants.InvalidationType;
   import scaleform.clik.controls.Button;
   import scaleform.clik.controls.ButtonBar;
   import scaleform.clik.controls.ToolTip;
   import scaleform.clik.core.UIComponent;
   import scaleform.clik.events.ButtonEvent;
   import scaleform.clik.events.ComponentEvent;
   import scaleform.clik.utils.Constraints;
   import scaleform.gfx.MouseEventEx;
   import survarium.Util;
   import survarium.data.IconContainer;
   import survarium.data.LocalizationData;
   import survarium.face.FaceChoice;
   import survarium.gsearch.LobbyGameSearch;
   import survarium.gsearch.MatchMakingSettings;
   import survarium.messages.MessageBase;
   import survarium.messages.MessageEnterName;
   import survarium.rooms.RoomsLook;
   import survarium.player.LocalPlayerProfile;
   import survarium.rooms.RoomsWindow;
   import survarium.constants.ClanState;
   import survarium.constants.Faction;
   
   public class StatusPanel extends UIComponent
   {
      
      private static var _iconContainer:IconContainer;
      
      public static const MATCH_SETTINGS:String = "matchSettings";
      
      public static const SHOW_DAILY_MESSAGE:String = "showDailyMessage";

      // dispatched when draw has laid the panel out (its exit and settings buttons placed): the
      // lobby draws those buttons above every modal where the panel draws them (LobbyMenu._corner)
      public static const LAID_OUT:String = "laidOut";

      // dispatched by the lobby button (the player panel's, in the premium button's place): the
      // lobby window opened or closed (LobbyMenu, exe patch 81, docs/notes/lobby-scenes.md)
      public static const LOBBY_WINDOW:String = "lobbyWindow";

      // dispatched by the face button (left of the lobby button): the faces' window opened or
      // closed (LobbyMenu, docs/notes/face-choice.md)
      public static const FACE_WINDOW:String = "faceWindow";

      // the lobby button: in the money corner's premium tile's place (0.21's top bar)
      public var btn_lobby:Button;

      // the face button: under the lobby button
      public var btn_face:Button;

      // the welcome back window's button (the daily bonus), by the faction's icon
      public var btn_daily:Button;

      private var _show_query:Boolean = true;
      
      private var _time:int;
      
      private var _margin:uint = 3;
      
      // the player level shown as the top-rank icon in place of its number
      private static const TOP_RANK_LEVEL:int = 100;
      
      // the welcome back window's victories a day (st_daily_bonus_description: the first three)
      private static const DAILY_PROGRESS_LAST:int = 3;
      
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
      
      public var dropDownButton:Button;
      
      public var btn_off:Button;
      
      public var playBtn:Button;
      
      public var btn_add_premium_money:Button;
      
      public var btn_add_regular_money:Button;
      
      public var btnChangeName:Button;
      
      public var play_container:MovieClip;
      
      public var changeNameFailedDelay:uint = 6000;
      
      public var changeNameDelay:uint = 1000;
      
      public var background:MovieClip;
      
      // the faction's icon and name (the player panel's): its rank and progress their hint
      public var factionHint:ToolTip;

      public var icon_generic:MovieClip;
      
      public var txGeneric:TextField;
      
      public var right_corner:MovieClip;
      
      public var left_corner:MovieClip;
      
      public var mid_back:MovieClip;
      
      public var newItemsIcon:MovieClip;
      
      public var videoTutorial:SrvLabel;

      public var labelInfo:SrvLabel;

      public var labelInfoAdmin:SrvLabel;
      
      public var changeNameCost:int;
      
      protected var _topMenu:MovieClip;
      
      protected var _changeNicknameMessage:MessageEnterName;
      
      public var matchSettings:*;
      
      protected var _activeFactionName:String = null;
      
      protected var _clanAbb:String = "";
      
      protected var _clanState:uint = ClanState.RESERVE;
      
      private var _vtMessage:MessageBase;
      
      protected var _factionData:Object;

      // The first notice's place under the player panel, and the space between notices.
      private static const NOTICES_TOP:Number = 108;

      private static const NOTICES_GAP:Number = 6;

      // The offline notice (showOffline); none online.
      private var _offline:OfflineNotice;


      // A clock where the gold balance was, visible until the last ordered answer.
      private var _sync:ReasonsTip = new ReasonsTip();

      public function showPending(value:Boolean) : void
      {
         if(!value && this._sync.visible)
         {
            this._sync.hideNow();
         }
         this._sync.visible = value;
         if(value)
         {
            this._sync.tipData = {name:LocalizationData.getName("st_srp_lobby_sync_pending")};
         }
      }

      // The game's own label of Play while it is the rooms' Leave, and ours.
      private var _roomsPlayLabel:String;

      private var _roomsOurLabel:String;
      
      // 0.21's top bar (srp-026g/flash/021d/lobby_menu's SrvStatusPanel, symbols.tsv; docs/notes/
      // ui-021-look.md): the player panel (name, level, its progress, the faction) on the left, Play in
      // the middle with the players and matches online under it, the money corner on the right with the
      // silver alone (no gold, no premium, silver no button: the owner, 2026-11-08), the lobby and face
      // buttons in the premium tile's place.
      public function StatusPanel()
      {
         super();
         this.icon_generic = this.right_corner.icon_generic;
         this.txGeneric = this.right_corner.txGeneric;
         this.txGeneric.mouseEnabled = false;
         this.placeCornerButtons();
         this._sync.x = this.icon_generic.x + this.icon_generic.width / 2;
         this._sync.y = this.icon_generic.y - 22;
         this._sync.focusable = false;
         this._sync.graphics.lineStyle(1.5,0xe3c98f);
         this._sync.graphics.beginFill(0x171717,0.8);
         this._sync.graphics.drawCircle(0,0,7);
         this._sync.graphics.endFill();
         this._sync.graphics.moveTo(0,-4);
         this._sync.graphics.lineTo(0,0);
         this._sync.graphics.lineTo(3,2);
         this.right_corner.addChild(this._sync);
         this._sync.validateNow();
         this._sync.tooltipRendererName = "SrvProfileTipRendererStyled";
         this._sync.visible = false;
         this.playBtn = this.play_container.playBtn;
         this.newItemsIcon.visible = false;
         this.placeNameButton();
         this.placeFaction();
         this.placeMatchSettings();
         this.placeNotices();
         this.panel_player.txLevel.text = "";
      }

      // The lobby and face buttons (0.21's brass SvButton1), one over the other in the premium tile's
      // place: the owner, 2026-10-31 "remove premium button and put lobby button there instead",
      // 2026-11-09 the face button beside it.
      private static const TILE_X:Number = 101;

      private static const TILE_Y:Number = 9;

      private static const TILE_W:Number = 186;

      private static const TILE_H:Number = 34;

      private static const TILE_GAP:Number = 6;

      // The welcome back window (the daily bonus): the money corner's first row, where the gold was,
      // its button (0.21's ButtonInfoHint) in the coin's place and the day's doubled victories
      // ("1/3") in the amount's, in the amount's format.
      private static const DAILY_X:Number = 304;

      private static const DAILY_Y:Number = 8;

      private var _dailyText:TextField;

      private function placeDaily() : void
      {
         this.btn_daily = new ButtonInfoHint();
         this.btn_daily.x = DAILY_X;
         this.btn_daily.y = DAILY_Y;
         this.right_corner.addChild(this.btn_daily);
         this.btn_daily.addEventListener(ButtonEvent.CLICK,this.showDailyMessage);
         var like:TextField = this.txGeneric;
         this._dailyText = new TextField();
         this._dailyText.defaultTextFormat = like.getTextFormat(0,1);
         this._dailyText.embedFonts = like.embedFonts;
         this._dailyText.antiAliasType = like.antiAliasType;
         this._dailyText.filters = like.filters;
         this._dailyText.selectable = false;
         this._dailyText.mouseEnabled = false;
         this._dailyText.autoSize = TextFieldAutoSize.LEFT;
         this._dailyText.x = like.x;
         this._dailyText.y = like.y - 46;
         this.right_corner.addChild(this._dailyText);
      }

      private function placeCornerButtons() : void
      {
         this.placeDaily();
         this.btn_lobby = this.cornerButton(TILE_Y);
         this.btn_face = this.cornerButton(TILE_Y + TILE_H + TILE_GAP);
         LocalizationData.addCallback(this.lobbyLabel,"st_srp_lobby_title");
         LocalizationData.addCallback(this.faceLabel,"st_srp_face");
         FaceChoice.shared().addEventListener(Event.CHANGE,this.onFaceChoice);
         this.onFaceChoice(null);
      }

      // The face button hidden with one face; shown before srp's account comes (the lobby is shown a
      // moment before it), so that it is there with the lobby button (face-choice.md).
      private function onFaceChoice(e:Event) : void
      {
         this.btn_face.visible = FaceChoice.shared().count != 1;
      }

      private function cornerButton(atY:Number) : Button
      {
         var button:Button = new SvButton1();
         button.x = TILE_X;
         button.y = atY;
         button.preventAutosizing = true;
         button.setSize(TILE_W,TILE_H);
         this.right_corner.addChild(button);
         return button;
      }

      private function lobbyLabel(text:String) : void
      {
         this.btn_lobby.label = text.toUpperCase();
      }

      private function faceLabel(text:String) : void
      {
         this.btn_face.label = text.toUpperCase();
      }

      // The nickname's rename (0.21's pencil, NameEditButton), after the name.
      private function placeNameButton() : void
      {
         this.btnChangeName = new NameEditButton();
         this.panel_player.addChild(this.btnChangeName);
         this.btnChangeName.addEventListener(ButtonEvent.CLICK,this.showChangeNameMessage);
         this.updateIconPosition();
      }

      // The faction: 0.21's icon and name in the player panel; its rank and progress their hint (an
      // area with no look over them), a press on them the missions (TopMenu.toggleQuests).
      private function placeFaction() : void
      {
         var icon:DisplayObject = this.panel_player.icon;
         var name:TextField = this.panel_player.textFieldFaction;
         this.factionHint = new hitnArea();
         this.factionHint.x = Math.min(icon.x,name.x);
         this.factionHint.y = icon.y;
         this.factionHint.width = Math.max(icon.x + icon.width,name.x + name.width) - this.factionHint.x;
         this.factionHint.height = name.y + name.height - icon.y;
         this.factionHint.buttonMode = true;
         this.factionHint.addEventListener(MouseEvent.CLICK,this.onFactionClick);
         this.panel_player.addChild(this.factionHint);
         name.text = " ";
         icon.visible = false;
      }

      // The match settings (the mode, and Player vs Bots: MatchMakingSettings) open from a button
      // under Play, 0.21's small silver one at Play's width; the settings themselves are still 0.26's
      // (a later step of ui-021-look.md).
      private function placeMatchSettings() : void
      {
         this.dropDownButton = new SvButton2Small();
         this.dropDownButton.preventAutosizing = true;
         this.dropDownButton.x = 0;
         this.dropDownButton.y = this.playBtn.y + this.playBtn.height + 2;
         this.dropDownButton.setSize(this.playBtn.width,26);
         this.play_container.addChild(this.dropDownButton);
         this.matchSettings = new SrvTopMatchSelection();
         this.matchSettings.y = this.play_container.y + this.dropDownButton.y + 28;
         addChild(this.matchSettings);
         this.matchSettings.playContainer = this.play_container;
         this.dropDownButton.addEventListener(ButtonEvent.CLICK,this.showMatchSettings);
         this.matchSettings.visible = false;
      }

      // The notices under the player panel, each 0.21's maintenance label (LabelMaintence): the replay
      // link (the game's video link: replay_link_026g.asm), the server's maintenance and admin notices;
      // the offline notice (OfflineNotice) above them.
      private function placeNotices() : void
      {
         this.videoTutorial = this.notice();
         this.videoTutorial.mouseEnabled = true;
         this.videoTutorial.buttonMode = true;
         this.videoTutorial.addEventListener(MouseEvent.CLICK,this.showVT);
         this.labelInfo = this.notice();
         this.labelInfoAdmin = this.notice();
      }

      private function notice() : SrvLabel
      {
         var label:SrvLabel = new LabelMaintence();
         label.visible = false;
         label.mouseEnabled = false;
         addChild(label);
         return label;
      }
      
      private function showMatchSettings(e:ButtonEvent) : void
      {
         this.openMatchSettings(!this.matchSettings.visible);
      }

      // The match settings under Play (the arrow beside the mode) are a transient window
      // (Transient): on the transient layer while open, over every window (the bar stays where it
      // is); another window opening, a press outside them or Esc closes them as the arrow does.
      // Their own dropdowns open from them.
      private function openMatchSettings(value:Boolean) : void
      {
         this.matchSettings.visible = value;
         if(value)
         {
            Transient.open(this.matchSettings,this.dropDownButton,function():void
            {
               openMatchSettings(false);
            });
         }
         else
         {
            Transient.closed(this.matchSettings);
         }
         dispatchEvent(new Event(MATCH_SETTINGS));
      }
      
      private function showDailyMessage(e:ButtonEvent) : void
      {
         dispatchEvent(new Event(SHOW_DAILY_MESSAGE));
      }
      
      public function set_info_label(value:String, text2:String = "") : void
      {
         this.labelInfo.visible = value != "";
         this.labelInfo.text = text2 != "" ? value + "  " + text2 : value;
         this.sortAdminMessages();
      }
      
      // The notices under the player panel, top down: offline (OfflineNotice), the replay link
      // (videoTutorial), the server's maintenance (labelInfo) and admin (labelInfoAdmin) notices, each
      // shown at 0.21's maintenance label's place and size (StatusPanel of 0.21d, its draw).
      private static const NOTICE_W:Number = 389;

      private static const NOTICE_H:Number = 33;

      private static const NOTICE_GAP:Number = 4;

      private function sortAdminMessages() : void
      {
         var x:Number = this.left_corner.x + 53;
         var top:Number = this.left_corner.height - 31;
         if(this._offline != null)
         {
            this._offline.x = x;
            this._offline.y = top;
            top += this._offline.plateHeight + NOTICE_GAP;
         }
         for each(var label:SrvLabel in [this.videoTutorial,this.labelInfo,this.labelInfoAdmin])
         {
            label.x = x;
            label.y = top;
            label.setSize(NOTICE_W,NOTICE_H);
            if(label.visible)
            {
               top += NOTICE_H + NOTICE_GAP;
            }
         }
      }

      // The game plays offline (exe patch 389, LobbyMenu.srp_offline, told once): its notice from
      // now on.
      public function showOffline() : void
      {
         this._offline = new OfflineNotice();
         this._offline.addEventListener(Event.CHANGE,this.onOfflineTexts);
         addChild(this._offline);
         this.sortAdminMessages();
      }

      private function onOfflineTexts(e:Event) : void
      {
         this.sortAdminMessages();
      }
      
      public function set_admin_label(valueLabel:String, text:String = "") : void
      {
         this.labelInfoAdmin.visible = valueLabel != "";
         this.labelInfoAdmin.text = text != "" ? valueLabel + ": " + text : valueLabel;
         this.sortAdminMessages();
      }
      
      public function set show_query(value:Boolean) : void
      {
         _show_query = value;
         this.panel_info_blog.tx_query.visible = value;
         this.panel_info_blog.query_icon.visible = value;
      }
      
      public function set active_faction_name(value:String) : void
      {
         trace("active_faction_name",value);
         _activeFactionName = value;
         this.updateFactionData(this._factionData);
      }
      
      public function set active_faction(value:int) : void
      {
         var icon:MovieClip = this.panel_player.icon;
         icon.mouseEnabled = false;
         icon.gotoAndStop(value != Faction.NONE ? value + 1 : 1);
         icon.visible = true;
      }
      
      public function set query(value:uint) : void
      {
         if(value > 0)
         {
            this.panel_info_blog.tx_query.text = value.toString();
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
      
      public function set players(value:uint) : void
      {
         this.panel_players_block.tx_online.text = Util.getNumberString(value);
         invalidate(InvalidationType.RENDERERS);
         this.reflowPlayers();
      }
      
      public function set games(value:uint) : void
      {
         this.panel_games_block.tx_online.text = Util.getNumberString(value);
         this.reflowPlayers();
      }
      
      public function set ping(value:uint) : void
      {
         this.panel_ping_block.textField.text = value.toString() + LocalizationData.getName("ping_postfix");
      }
      
      public function set player_level(value:uint) : void
      {
         // one badge at a time: the icon at the top rank, the ring with the number below it
         var topRank:Boolean = value == TOP_RANK_LEVEL;
         this.panel_player.top_rank_icon.visible = topRank;
         this.panel_player.txLevel.visible = !topRank;
         this.panel_player.txLevel.text = topRank ? "" : value.toString();
      }
      
      public function set progress_hint(value:String) : void
      {
         trace("progressHint::",value);
         this.panel_player.hintButton.tipData = {name:value};
      }
      
      public function set player_progress(value:uint) : void
      {
         this.panel_player.progress_indicator.value = value;
      }
      
      public function handleNicknameValidation(result:Boolean, name:String = null, message:String = null) : void
      {
         if((this._changeNicknameMessage))
         {
            this._changeNicknameMessage.handleNicknameValidation(result,name,message);
         }
      }
      
      public function setNewItems(value:uint) : void
      {
         this.newItemsIcon.visible = value != 0;
         this.newItemsIcon.textField.text = value.toString();
         this.newItemsIcon.x = this._topMenu.x + ((this._topMenu.tabPage as ButtonBar).buttonWidth + (this._topMenu.tabPage as ButtonBar).spacing) * ((this._topMenu as TopMenu).SHOP_INDEX + 1) - 45;
         this.newItemsIcon.y = this._topMenu.y + 20;
         addChild(this.newItemsIcon);
      }
      
      public function setTopMenu(value:MovieClip) : void
      {
         _topMenu = value;
      }
      
      public function setPlayerName(value:String) : void
      {
         this.panel_player.textFieldName.text = this._clanAbb && (this._clanState == ClanState.OVERVIEW || this._clanState == ClanState.MANAGE) ? "[" + this._clanAbb + "] " + value : value;
         this.panel_player.textFieldName.mouseEnabled = false;
         this.panel_player.textFieldName.mouseChildren = false;
         this.updateIconPosition();
      }
      
      public function setPlayerClanAbb(value:String) : void
      {
         _clanAbb = value;
         this.setPlayerName(PlayerInfo.nickname);
      }
      
      public function setPlayerClanState(value:uint) : void
      {
         _clanState = value;
         this.setPlayerName(PlayerInfo.nickname);
      }
      
      public function setStatusMessage(value:String, firstTime:Boolean) : void
      {
         _anno_message = value;
         var tx:TextField = this.panel_message.textField;
         tx.text = value;
         tx.text = tx.getLineText(0);
         var charIndex:uint = tx.length;
         while(tx.textWidth > tx.width && (charIndex))
         {
            tx.getCharBoundaries(charIndex);
            tx.text = tx.text.substr(0,charIndex) + "...";
            charIndex--;
         }
         if(firstTime)
         {
            this.onClickMessage();
         }
      }
      
      public function setMoneyData(generic:uint) : void
      {
         this.panel_player.hintButton.alpha = 0;
         trace("setMoneyData",this.btn_add_regular_money);
         this.txGeneric.text = Util.getMoneyString(generic);
         invalidateData();
      }
      
      public function show_match_making(bool:Boolean) : void
      {
         // The game's search panel is not shown to a room's member (or right
         // after Play), whom the server sends to its room's match through the
         // game's queue state (survarium.rooms).
         if(bool && RoomsWindow.me != null && RoomsWindow.me.hidesSearch())
         {
            return;
         }
         if(bool)
         {
            this.lobbyGameSearch.reset_sync();
            this.lobbyGameSearch.init();
            this.reflowPlayers(true);
         }
         else
         {
            this.lobbyGameSearch.close();
            this.reflowPlayers(true);
         }
      }
      
      public function setProfileCost(value:uint, money:uint) : void
      {
      }
      
      public function selectProfile(value:uint) : void
      {
      }
      
      public function setupProfiles(p:Array) : void
      {
      }
      
      public function onStageResize(event:Event = null) : void
      {
         invalidate(InvalidationType.SETTINGS);
      }
      
      override protected function configUI() : void
      {
         super.configUI();
         // Play greyed from the start until the presets' reasons are known
         // (presets.md): the game may show the lobby before its first word
         // on Play, and a quick press went through.
         if(!LocalPlayerProfile.reasonsKnown())
         {
            this.playBtn.enabled = false;
         }
         var tx:TextField = this.txGeneric;
         var txF:TextFormat = tx.getTextFormat(0,1);
         tx.autoSize = TextFieldAutoSize.LEFT;
         tx.defaultTextFormat = txF;
         LocalizationData.addButton(this.playBtn,"Play");
         panel_games_block = this.mid_back.getChildByName("panel_games_block") as MovieClip;
         panel_players_block = this.mid_back.getChildByName("panel_players_block") as MovieClip;
         // 0.21's constraints (StatusPanel of 0.21d)
         constraints.addElement("btn_settings",this.btn_settings,Constraints.RIGHT);
         constraints.addElement("btn_off",this.btn_off,Constraints.RIGHT);
         constraints.addElement("play_container",this.play_container,Constraints.CENTER_H);
         constraints.addElement("mid_back",this.mid_back,Constraints.CENTER_H);
         constraints.addElement("panel_info_blog",this.panel_info_blog,Constraints.RIGHT);
         constraints.addElement("panel_player",this.panel_player,Constraints.LEFT);
         constraints.addElement("panel_time_block",this.panel_time_block,Constraints.RIGHT);
         constraints.addElement("panel_ping_block",this.panel_ping_block,Constraints.RIGHT);
         constraints.addElement("lobbyGameSearch",this.lobbyGameSearch,Constraints.CENTER_H);
         constraints.addElement("right_corner",this.right_corner,Constraints.RIGHT);
         constraints.addElement("left_corner",this.left_corner,Constraints.LEFT);
         constraints.addElement("matchSettings",this.matchSettings,Constraints.CENTER_H);
         this.matchSettings.addEventListener(MatchMakingSettings.TOURNAMENT_DESELECTED,this.updateMatchSettings);
         this.matchSettings.addEventListener(MatchMakingSettings.TOURNAMENT_SELECTED,this.updateMatchSettings);
         if((this._topMenu))
         {
            this._topMenu.y = -5;
            addChildAt(this._topMenu,getChildIndex(this.play_container) - 1);
            constraints.addElement("top_menu",this._topMenu,Constraints.CENTER_H);
         }
         this.btn_lobby.addEventListener(ButtonEvent.CLICK,this.onClickLobby);
         this.btn_face.addEventListener(ButtonEvent.CLICK,this.onClickFace);
         var date:Date = new Date();
         _time = getTimer() - date.milliseconds - int(date.seconds) * 1000;
         this.updateTime();
         this.btn_settings.addEventListener(MouseEvent.CLICK,this.onClickSettings);
         this.btn_off.addEventListener(MouseEvent.CLICK,this.onClickOff);
         this.playBtn.addEventListener(ButtonEvent.CLICK,this.play_button_clicked);
         addEventListener(Event.ENTER_FRAME,this.onEnterFrame);
         this.panel_player.top_rank_icon.mouseEnabled = false;
         this.panel_player.top_rank_icon.visible = false;
         this.lobbyGameSearch.mouseEnabled = false;
         this.lobbyGameSearch.visible = false;
         this.btn_settings.tooltipRendererName = "SrvProfileTipRenderer";
         this.btn_off.tooltipRendererName = "SrvProfileTipRenderer";
         this.btnChangeName.tooltipRendererName = "SrvProfileTipRenderer";
         this.factionHint.tooltipRendererName = "SrvProfileTipRendererStyled";
         this.panel_player.hintButton.tooltipRendererName = "SrvProfileTipRenderer";
         this.btn_daily.tooltipRendererName = "SrvProfileTipRenderer";
         LocalizationData.addTextField(this.panel_player.textFieldLevel,"LEVEL");
         var levelFormat:TextFormat = this.panel_player.textFieldLevel.getTextFormat();
         levelFormat.size = Number(levelFormat.size) + 2;
         this.panel_player.textFieldLevel.setTextFormat(levelFormat);
         this.panel_player.textFieldLevel.defaultTextFormat = levelFormat;
         this.panel_ping_block.visible = false;
         LocalizationData.addCallback(this.updateButtons,"btn_settings_label");
         stage.addEventListener(Event.RESIZE,this.onStageResize);
         players = 0;
         games = 0;
         this.sortAdminMessages();
      }
      
      public function showVideoTutorialLink(bool:Boolean) : void
      {
         this.videoTutorial.visible = bool;
         this.sortAdminMessages();
      }
      
      private function showVT(e:MouseEvent) : void
      {
         trace("video_tutorial_link_clicked");
         if((this._vtMessage))
         {
            return;
         }
         var object:Object = {
            text:LocalizationData.getName("go_to_video_tutorial_message"),
            onYes:this.gotoVideoTutorial,
            label_ok:LocalizationData.getName("btn_go_to_online_store"),
            label_cancel:LocalizationData.getName("cancel")
         };
         _vtMessage = Message.showMessage("apply",object,true);
         this._vtMessage.addEventListener(Event.REMOVED_FROM_STAGE,this.onVTRemoved);
      }
      
      private function onVTRemoved(e:Event) : void
      {
         e.target.removeEventListener(Event.REMOVED_FROM_STAGE,this.onVTRemoved);
         _vtMessage = null;
      }
      
      private function gotoVideoTutorial() : void
      {
         trace("video_tutorial_link_clicked");
         ExternalInterface.call("video_tutorial_link_clicked");
      }
      

      private function updateMatchSettings(e:Event) : void
      {
         var selectedOption:String = (this.matchSettings.checkBoxClan.selected) ? LocalizationData.getName("match_settings_clan_match") : LocalizationData.getName("match_settings_checkbox_PVP");
         this.dropDownButton.label = selectedOption;
      }
      
      public function setFactionProgress(value:Object) : void
      {
         trace("setVFactionProgress::",value,"|",this._activeFactionName);
         _factionData = value;
         this.updateFactionData(value);
      }
      
      // 0.21 shows the faction's name in the player panel (as it comes); its rank and label, and the
      // progress to the next rank, are the hint of its icon and name.
      protected function updateFactionData(value:Object) : void
      {
         var name:TextField = this.panel_player.textFieldFaction;
         name.defaultTextFormat = name.getTextFormat();
         name.text = this._activeFactionName ? this._activeFactionName : " ";
         var tipText:String = this._activeFactionName ? Util.styledChar(this._activeFactionName,"white") : "";
         if(value)
         {
            tipText += "\n" + value.faction_rank + ", " + value.faction_label + "\n" + int(value.faction_progress) + "%";
         }
         this.factionHint.tipData = {
            tipText:tipText,
            name:tipText,
            faction_label:value ? value.faction_label : "",
            faction_rank:value ? value.faction_rank : ""
         };
      }
      
      // 0.21's layout (StatusPanel of 0.21d, its draw): up to an aspect of 1.85 the bar is 1920 wide
      // at most with its corners' bridges; wider, it spans the lobby with the corners at its edges and
      // no bridges. The constraints move its parts to their edges or the middle; none is stretched.
      override protected function draw() : void
      {
         var wide:Boolean = MainScene.stageWidth / MainScene.stageHeight >= 1.85;
         this.right_corner.bridge_top_panel.visible = !wide;
         this.left_corner.bridge_top_panel.visible = !wide;
         if(isInvalid(InvalidationType.SETTINGS))
         {
            setActualScale(1,1);
            if((constraints))
            {
               constraints.update(wide ? MainScene.stageWidth : Math.min(MainScene.stageWidth,1920),_originalHeight);
            }
         }
         this.dropDownButton.x = this.playBtn.x;
         if(this.dropDownButton.width != this.playBtn.width)
         {
            this.dropDownButton.width = this.playBtn.width;
         }
         this.sortAdminMessages();
         dispatchEvent(new Event(LAID_OUT));
      }
      
      override protected function preInitialize() : void
      {
         constraints = new Constraints(this,ConstrainMode.COUNTER_SCALE);
      }
      
      // The players and matches online sit where 0.21's bar has them (under Play, in mid_back).
      private function reflowPlayers(useAnimations:Boolean = false) : void
      {
      }
      
      public function showChangeNameMessage(e:ButtonEvent = null) : void
      {
         var messageData:Object = {
            nickname:PlayerInfo.nickname,
            cost:this.changeNameCost,
            changeNameFailedDelay:this.changeNameFailedDelay,
            changeNameDelay:this.changeNameDelay
         };
         _changeNicknameMessage = Message.showMessage("change_name",messageData);
      }
      
      private function updateButtons(value:* = null, value2:* = null) : void
      {
         this.btn_settings.data = {name:LocalizationData.getName("btn_settings_label")};
         this.btn_off.data = {name:LocalizationData.getName("btn_exit_label")};
         this.btnChangeName.data = {name:LocalizationData.getName("btn_change_name_label")};
         this.videoTutorial.text = LocalizationData.getName("youtube_video_tutorial_button");
         this.dropDownButton.label = LocalizationData.getName("match_settings_checkbox_PVP");
         this.dailyHint();
      }

      // The welcome back window's progress: the day's doubled victories (of three), in the button's hint.
      private var _dayProgress:uint = 0;

      public function set_day_progress(value:uint) : void
      {
         this._dayProgress = value;
         this.dailyHint();
      }

      private function dailyHint() : void
      {
         this._dailyText.text = Math.min(this._dayProgress,DAILY_PROGRESS_LAST) + "/" + DAILY_PROGRESS_LAST;
         this.btn_daily.data = {name:LocalizationData.getName("daily_bonus_hint") + "\n" + LocalizationData.getName("daily_bonus_progress") + ": " + Math.min(this._dayProgress,DAILY_PROGRESS_LAST) + "/" + DAILY_PROGRESS_LAST};
      }
      
      private function hideProfilesList(e:Event) : void
      {
      }
      
      private function showProfilesList(e:Event) : void
      {
      }
      
      private function play_button_clicked(e:ButtonEvent) : void
      {
         if(this.playRooms())
         {
            return;
         }
         this.playBtn.selected = false;
         this.playBtn.focused = 0;
         trace("play_button_clicked");
         ExternalInterface.call("play_button_clicked");
         if(RoomsWindow.me != null)
         {
            RoomsWindow.me.played();
         }
      }
      
      private function onClickOff() : void
      {
         var object:Object = {
            text:LocalizationData.getName("game_exit_message"),
            onYes:this.callExit,
            label_ok:LocalizationData.getName("yes"),
            label_cancel:LocalizationData.getName("no")
         };
         Message.showMessage("apply",object,true);
      }
      
      private function callExit() : void
      {
         ExternalInterface.call("power_off_button_click");
      }
      
      private function onFactionClick(e:MouseEvent) : void
      {
         if(this._topMenu != null)
         {
            (this._topMenu as TopMenu).toggleQuests();
         }
      }

      private function onClickLobby(e:ButtonEvent) : void
      {
         dispatchEvent(new Event(LOBBY_WINDOW));
      }

      private function onClickFace(e:ButtonEvent) : void
      {
         dispatchEvent(new Event(FACE_WINDOW));
      }

      private function onClickSettings() : void
      {
         ExternalInterface.call("show_settings");
      }
      
      private function onClickMessage(e:MouseEventEx = null) : void
      {
         if(!e || e.buttonIdx == MouseEventEx.LEFT_BUTTON)
         {
            Message.showMessage("anno",{text:this._anno_message},true);
         }
      }
      
      private function onEnterFrame(e:Event) : void
      {
         if(getTimer() - this._time >= 60000)
         {
            _time = getTimer();
            this.updateTime();
         }
      }
      
      // 0.21's clock under the bar's right half (the player's own time).
      private function updateTime() : void
      {
         var date:Date = new Date();
         this.panel_time_block.txTime.text = Util.getZeroString(date.hours,2) + ":" + Util.getZeroString(date.minutes,2);
      }
      
      // The rename's pencil after the name.
      private function updateIconPosition(e:Event = null) : void
      {
         var name:* = this.panel_player.textFieldName;
         this.btnChangeName.x = name.x + name.getWidth() + 10;
         this.btnChangeName.y = name.y + 4;
      }
      
      // Play in a room or a room's queue (survarium.rooms): "Leave room" or
      // "Leave queue" (`word`), red, on whatever the game's own Play is (a
      // squad's member, a kit the game refuses: Leave needs none of its
      // conditions), grey from a press until its answer (`asking`). A
      // squad's soldier elsewhere: greyed, "In squad" (its leader plays for
      // both, squads.md; the owner's of 2026-10-31).
      // Otherwise the game's own label and look. `each`: the frame's call,
      // which leaves the game's own Play enabled as the game sets it.
      public function showRoomsPlay(leaving:Boolean, queued:Boolean, asking:Boolean, each:Boolean, nativePlay:Boolean, word:String) : void
      {
         var btn:* = this.playBtn;
         if(leaving || queued || !each)
         {
            // Play greyed while a reason holds (the kit a match would take
            // can not play, the maintenance rule: the server's own rule,
            // presets.md); Leave never. Never lit where the game keeps it off.
            var blocked:Boolean = !leaving && !queued && !LocalPlayerProfile.mayPlay();
            var on:Boolean = !asking && (leaving || queued || nativePlay && !blocked);
            if(btn.enabled != on)
            {
               btn.enabled = on;
            }
            this.showPlayReasons(blocked);
         }
         var soldier:Boolean = !leaving && !queued && LocalPlayerProfile.squadSoldier();
         // In the case of the game's own label (its Play is in capitals).
         var gameLabel:String = this._roomsPlayLabel != null ? this._roomsPlayLabel : String(btn.label);
         var label:String = soldier ? LocalizationData.getName("st_srp_play_in_squad") : word;
         if(gameLabel != "" && gameLabel == gameLabel.toUpperCase())
         {
            label = label.toUpperCase();
         }
         if(leaving || queued || soldier)
         {
            // The game sets its own label again (its language): ours over it
            // each time.
            if(btn.label != label)
            {
               if(this._roomsPlayLabel == null)
               {
                  this._roomsPlayLabel = btn.label;
               }
               btn.label = label;
            }
            this._roomsOurLabel = label;
            this.tintPlay(soldier ? new ColorTransform() : RoomsLook.RED_TINT);
         }
         else if(this._roomsPlayLabel != null)
         {
            if(btn.label == this._roomsOurLabel)
            {
               btn.label = this._roomsPlayLabel;
            }
            this._roomsPlayLabel = null;
            this._roomsOurLabel = null;
            this.tintPlay(new ColorTransform());
         }
      }

      // The greyed Play's tip: every reason, a line each (the game's
      // tooltip; a disabled button takes no hover, so it lies over it).
      private var _playReasons:Sprite;
      
      private function showPlayReasons(blocked:Boolean) : void
      {
         var btn:* = this.playBtn;
         if(this._playReasons != null)
         {
            if(this._playReasons.parent != null)
            {
               this._playReasons.parent.removeChild(this._playReasons);
            }
            this._playReasons = null;
         }
         if(!blocked || btn.parent == null || LocalPlayerProfile.reasons() == "")
         {
            return;
         }
         this._playReasons = LocalPlayerProfile.reasonTip(btn.parent,btn.x,btn.y,btn.width,btn.height);
      }
      
      // Play's art tinted, its label not: the text stays white, as PLAY's
      // (the owner's of 2026-10-20). Every part of the button but the one
      // that holds its text field takes the tint (as the rooms window's
      // Switch room).
      private function tintPlay(tint:ColorTransform) : void
      {
         RoomsLook.skinTint(this.playBtn,tint);
      }
      
      // Rooms are srp's only PvP (survarium.rooms): Play goes straight into
      // a room, no search shown; in a room it is "Leave room", in a room's
      // queue "Leave queue" (true: done). The game's own Play, its search,
      // is never run from this button (a JOIN and a match against bots call
      // it themselves).
      private function playRooms() : Boolean
      {
         var rooms:RoomsWindow = RoomsWindow.me;
         try
         {
            if(rooms == null)
            {
               return false;
            }
            if(rooms.leavesRoom())
            {
               rooms.leaveRoom();
            }
            else if(rooms.leavesQueue())
            {
               rooms.leaveQueue();
            }
            else
            {
               rooms.quickPlay();
            }
            return true;
         }
         catch(err:Error)
         {
         }
         return false;
      }
   }
}

