package survarium.controls
{
   import flash.display.BitmapData;
   import flash.display.DisplayObject;
   import flash.display.MovieClip;
   import flash.display.Sprite;
   import flash.events.Event;
   import flash.events.MouseEvent;
   import flash.external.ExternalInterface;
   import flash.geom.Matrix;
   import flash.geom.Rectangle;
   import flash.text.TextField;
   import flash.utils.getTimer;
   import scaleform.clik.controls.Button;
   import scaleform.clik.core.UIComponent;
   import scaleform.clik.events.ButtonEvent;
   import survarium.Util;
   import survarium.constants.ClanState;
   import survarium.data.LocalizationData;
   import survarium.gsearch.LobbyGameSearch;
   import survarium.messages.MessageEnterName;
   import survarium.player.LocalPlayerProfile;
   import survarium.player.ReasonsTip;
   import survarium.rooms.RoomsWindow;

   public class StatusPanel extends UIComponent
   {
      public static const MATCH_SETTINGS:String = "matchSettings";
      public static const SHOW_DAILY_MESSAGE:String = "showDailyMessage";
      public static const LAID_OUT:String = "laidOut";
      public static const LOBBY_WINDOW:String = "lobbyWindow";
      public static const FACE_WINDOW:String = "faceWindow";

      // SrvStatusPanel's named children on the original timeline.
      public var panel_player:MovieClip;
      public var panel_time_block:MovieClip;
      public var panel_info_blog:MovieClip;
      public var panel_ping_block:MovieClip;
      public var play_container:MovieClip;
      public var btn_settings:Button;
      public var btn_off:Button;
      public var right_corner:MovieClip;
      public var left_corner:MovieClip;
      public var mid_back:MovieClip;
      public var newItemsIcon:MovieClip;

      public var playBtn:Button;
      public var btnChangeName:Button = new NameEditButton();
      public var changeNameDelay:uint = 1000;
      public var changeNameFailedDelay:uint = 6000;
      public var changeNameCost:int;
      private var _changeNicknameMessage:MessageEnterName;
      private var _clanAbb:String = "";
      private var _clanState:uint = ClanState.RESERVE;

      // Tournament callbacks still have a target. Nothing mounts the
      // matchmaking selector or restores its queue from an old account.
      public var matchSettings:SrvTopMatchSelection = new SrvTopMatchSelection();
      public var lobbyGameSearch:LobbyGameSearch = new LobbyGameSearchPrepare();
      private var menu:TopMenu;
      private var faction:FactionPanel;
      private var portrait:PortraitMenu;
      private var panel_players_block:MovieClip;
      private var panel_games_block:MovieClip;
      private var _show_query:Boolean = true;
      private var balance:uint;
      private var offline:OfflineNotice;
      private var notice:SrvLabel;
      private var admin:SrvLabel;
      private var replay:SrvLabel;
      private var announcement:SrvLabel;
      private var message:String;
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

      public function StatusPanel()
      {
         super();
         mouseEnabled = false;
         playBtn = play_container.playBtn;
         panel_games_block = mid_back.panel_games_block;
         panel_players_block = mid_back.panel_players_block;
         newItemsIcon.visible = false;
         panel_player.textFieldFaction.visible = false;
         panel_player.top_rank_icon.visible = false;
         panel_player.progress_indicator.scaleX *= 232 / panel_player.progress_indicator.getBounds(this).width;
         panel_ping_block.visible = false;
         query = 0;
         panel_time_block.visible = false;
         lobbyGameSearch.visible = false;
         matchSettings.visible = false;
         addChild(lobbyGameSearch);
         lobbyGameSearch.x = 960 - lobbyGameSearch.width / 2;
         lobbyGameSearch.y = 140;
         addChild(btnChangeName);
         btnChangeName.y = 10;
         btnChangeName.preventAutosizing = true;
         btnChangeName.constraintsDisabled = true;
         btnChangeName.addEventListener(ButtonEvent.CLICK,showChangeNameMessage);
         _sync.x = 40;
         _sync.y = 48;
         this._sync.focusable = false;
         this._sync.graphics.lineStyle(1.5,0xe3c98f);
         this._sync.graphics.beginFill(0x171717,0.8);
         this._sync.graphics.drawCircle(0,0,7);
         this._sync.graphics.endFill();
         this._sync.graphics.moveTo(0,-4);
         this._sync.graphics.lineTo(0,0);
         this._sync.graphics.lineTo(3,2);
         this.panel_player.addChild(this._sync);
         this._sync.validateNow();
         this._sync.tooltipRendererName = "SrvProfileTipRendererStyled";
         this._sync.visible = false;
         notice = makeNotice();
         admin = makeNotice();
         replay = makeNotice();
         announcement = makeNotice();
         replay.addEventListener(MouseEvent.CLICK,openReplay);
         announcement.addEventListener(MouseEvent.CLICK,openMessage);
         fitRightCorner();
         portrait = new PortraitMenu(this);
         addChild(portrait);
      }

      // The old account plate has a divider after 193 px, then currency.
      // Continue the undivided texture up to the original 58 px button rail.
      private function fitRightCorner() : void
      {
         var plate:DisplayObject = right_corner.getChildAt(1);
         var bounds:Rectangle = plate.getBounds(right_corner);
         var texture:BitmapData = new BitmapData(447,99,true,0);
         texture.draw(plate,new Matrix(1,0,0,1,plate.x-bounds.x,plate.y-bounds.y));
         plate.visible = false;
         var fill:Sprite = new Sprite();
         fill.x = bounds.x;
         fill.y = bounds.y;
         fill.mouseEnabled = false;
         fill.graphics.beginBitmapFill(texture,new Matrix(389/193,0,0,1),false,true);
         fill.graphics.drawRect(0,0,389,99);
         fill.graphics.endFill();
         fill.graphics.beginBitmapFill(texture,null,false);
         fill.graphics.drawRect(389,0,58,99);
         fill.graphics.endFill();
         right_corner.addChild(fill);
      }

      public function setTopMenu(value:MovieClip) : void
      {
         menu = TopMenu(value);
         menu.tabPage.buttonWidth = 100;
         menu.tabPage.width = 840;
         menu.x = 537;
         menu.y = -5;
         addChildAt(menu,getChildIndex(play_container));
         faction = new FactionPanel(this,menu);
         menu.faction = faction;
         addChild(faction);
      }

      override protected function configUI() : void
      {
         super.configUI();
         if(!LocalPlayerProfile.reasonsKnown()) playBtn.enabled = false;
         playBtn.addEventListener(ButtonEvent.CLICK,play_button_clicked);
         btn_settings.addEventListener(MouseEvent.CLICK,onClickSettings);
         btn_off.addEventListener(MouseEvent.CLICK,onClickOff);
         btn_settings.tooltipRendererName = btn_off.tooltipRendererName = "SrvProfileTipRenderer";
         btnChangeName.tooltipRendererName = "SrvProfileTipRenderer";
         LocalizationData.addCallback(labels,"btn_settings_label");
         stage.addEventListener(Event.RESIZE,onStageResize,false,-1);
         onStageResize();
      }

      private function labels(settings:String) : void
      {
         panel_player.textFieldLevel.text = LocalizationData.getName("st_srp_rooms_level").toUpperCase();
         if(!playBtn.label || playBtn.label == "Label") playBtn.label = LocalizationData.getName("Play").toUpperCase();
         btn_settings.data = {name:settings};
         btn_off.data = {name:LocalizationData.getName("btn_exit_label")};
         btnChangeName.data = {name:LocalizationData.getName("btn_change_name_label")};
         replay.text = LocalizationData.getName("youtube_video_tutorial_button");
      }

      public function onStageResize(e:Event = null) : void
      {
         x = (MainScene.stageWidth - 1920) / 2;
         dispatchEvent(new Event(LAID_OUT));
      }

      public function setNewItems(value:uint) : void
      {
         newItemsIcon.visible = value != 0;
         newItemsIcon.textField.text = String(value);
         newItemsIcon.x = menu.x + 171;
         newItemsIcon.y = menu.y + 20;
         addChild(newItemsIcon);
      }

      public function set active_faction_name(value:String) : void { faction.faction = value; }
      public function set active_faction(value:int) : void { faction.icon = value; }
      public function setFactionProgress(value:Object) : void { faction.reputation = value; }
      public function set players(value:uint) : void { panel_players_block.tx_online.text = Util.getNumberString(value); }
      public function set games(value:uint) : void { panel_games_block.tx_online.text = Util.getNumberString(value); }
      public function set ping(value:uint) : void { panel_ping_block.textField.text = value + LocalizationData.getName("ping_postfix"); }
      public function set player_level(value:uint) : void
      {
         panel_player.top_rank_icon.visible = value == 100;
         panel_player.txLevel.text = value == 100 ? "" : String(value);
      }

      public function setPlayerName(value:String) : void
      {
         var clan:Boolean = _clanAbb && (_clanState == ClanState.OVERVIEW || _clanState == ClanState.MANAGE);
         var text:FixedText = panel_player.textFieldName;
         text.fittedText = clan ? "[" + _clanAbb + "] " + value : value;
         text.mouseEnabled = text.mouseChildren = false;
         btnChangeName.x = 155 + text.getWidth();
      }

      public function setMoneyData(generic:uint) : void
      {
         balance = generic;
         if(menu && menu.equipment) menu.equipment.silver = generic;
      }

      public function get silver() : uint { return balance; }

      // Kept for the game's old account callbacks.
      public function set_day_progress(value:uint) : void {}
      public function setProfileCost(value:uint,money:uint) : void {}

      private function makeNotice() : SrvLabel
      {
         var label:SrvLabel = new LabelMaintence();
         label.visible = false;
         label.x = 112;
         label.setSize(389,33);
         addChild(label);
         return label;
      }

      private function placeNotices() : void
      {
         var pos:int = 104;
         if(offline)
         {
            offline.x = 112;
            offline.y = pos;
            pos += offline.plateHeight + 4;
         }
         for each(var item:SrvLabel in [replay,notice,admin,announcement])
         {
            item.y = pos;
            if(item.visible) pos += 37;
         }
      }

      public function showOffline() : void
      {
         if(offline) return;
         offline = new OfflineNotice();
         addChild(offline);
         offline.addEventListener(Event.CHANGE,function(e:Event):void { placeNotices(); });
         placeNotices();
      }

      public function set_info_label(value:String, time:String = "") : void
      {
         notice.text = value + (time ? "  " + time : "");
         notice.visible = Boolean(value);
         placeNotices();
      }

      public function set_admin_label(value:String, text:String = "") : void
      {
         admin.text = value + (text ? "  " + text : "");
         admin.visible = Boolean(value);
         placeNotices();
      }

      public function setStatusMessage(value:String, firstTime:Boolean) : void
      {
         message = value;
         announcement.text = value;
         announcement.visible = Boolean(value);
         placeNotices();
         if(value && firstTime) openMessage();
      }

      private function openMessage(e:MouseEvent = null) : void
      {
         Message.showMessage("anno",{text:message},true);
      }

      public function showVideoTutorialLink(value:Boolean) : void
      {
         replay.visible = value;
         placeNotices();
      }

      private function openReplay(e:MouseEvent) : void
      {
         ExternalInterface.call("video_tutorial_link_clicked");
      }

      private function play_button_clicked(e:ButtonEvent) : void
      {
         var rooms:RoomsWindow = RoomsWindow.me;
         if(!rooms || !playBtn.enabled || Transient.any()) return;
         playBtn.selected = false;
         playBtn.focused = 0;
         if(rooms.leavesRoom()) rooms.leaveRoom();
         else if(rooms.leavesQueue()) rooms.leaveQueue();
         else rooms.quickPlay();
      }

      public function set show_query(value:Boolean) : void
      {
         _show_query = value;
         this.panel_info_blog.tx_query.visible = value;
         this.panel_info_blog.query_icon.visible = value;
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
         var editor:InlineNickname = Transient.top() as InlineNickname;
         if(editor)
         {
            editor.validated(result,name,message);
         }
         else if(this._changeNicknameMessage)
         {
            this._changeNicknameMessage.handleNicknameValidation(result,name,message);
         }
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
         }
         else
         {
            this.lobbyGameSearch.close();
         }
      }

      public function showChangeNameMessage(e:ButtonEvent = null) : void
      {
         if(changeNameCost == 0)
         {
            new InlineNickname(this,panel_player.textFieldName,PlayerInfo.nickname,changeNameDelay,changeNameFailedDelay);
            return;
         }
         // Keep explicit purchase confirmation on a server that charges silver.
         var messageData:Object = {
            nickname:PlayerInfo.nickname,
            cost:this.changeNameCost,
            changeNameFailedDelay:this.changeNameFailedDelay,
            changeNameDelay:this.changeNameDelay
         };
         _changeNicknameMessage = Message.showMessage("change_name",messageData);
      }

      private function onClickOff(e:MouseEvent) : void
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

      private function onClickSettings(e:MouseEvent) : void
      {
         ExternalInterface.call("show_settings");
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
         }
         else if(this._roomsPlayLabel != null)
         {
            if(btn.label == this._roomsOurLabel)
            {
               btn.label = this._roomsPlayLabel;
            }
            this._roomsPlayLabel = null;
            this._roomsOurLabel = null;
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
   }
}
