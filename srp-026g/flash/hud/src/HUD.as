package
{
   import flash.display.Bitmap;
   import flash.display.BitmapData;
   import flash.display.BlendMode;
   import flash.display.DisplayObject;
   import flash.display.DisplayObjectContainer;
   import flash.display.Graphics;
   import flash.display.MovieClip;
   import flash.display.Sprite;
   import flash.geom.Matrix;
   import flash.events.Event;
   import flash.events.MouseEvent;
   import flash.events.TimerEvent;
   import flash.external.ExternalInterface;
   import flash.filters.ColorMatrixFilter;
   import flash.geom.Point;
   import flash.geom.Rectangle;
   import flash.text.StyleSheet;
   import flash.text.TextField;
   import flash.text.TextFieldAutoSize;
   import flash.text.TextFormat;
   import flash.utils.Dictionary;
   import flash.utils.Timer;
   import flash.utils.clearTimeout;
   import flash.utils.getDefinitionByName;
   import flash.utils.setTimeout;
   import scaleform.clik.controls.Button;
   import scaleform.clik.controls.TileList;
   import scaleform.clik.data.DataProvider;
   import scaleform.clik.layout.Layout;
   import scaleform.clik.layout.LayoutData;
   import survarium.Util;
   import survarium.constants.BodyPartState;
   import survarium.chat.RoomHistory;
   import survarium.constants.Colors;
   import survarium.constants.CombatAction;
   import survarium.constants.CombatLogTeam;
   import survarium.constants.Faction;
   import survarium.constants.MinimapPosition;
   import survarium.constants.ProfileState;
   import survarium.constants.SquadState;
   import survarium.constants.Team;
   import survarium.constants.TeamSide;
   import survarium.controls.DeathEyes;
   import survarium.controls.ShortMessage;
   import survarium.controls.Minimap;
   import survarium.controls.PlayerRowMenu;
   import survarium.controls.ForcedView;
   import survarium.controls.HoldCharge;
   import survarium.controls.PerfReadout;
   import survarium.mission.MissionPanel;
   import survarium.mission.MissionNow;
   import survarium.mission.MissionPrompt;
   import survarium.modes.ArtefactHuntLook;
   import survarium.modes.ArtefactHuntRow;
   import survarium.modes.ArtefactHuntState;
   import survarium.modes.CatchBatteryRow;
   import survarium.modes.CatchBatteryState;
   import survarium.modes.FactionHeader;
   import survarium.modes.FfaProgress;
   import survarium.modes.FrozenPlaces;
   import survarium.modes.MarkedPlaces;
   import survarium.modes.RevealedPlaces;
   import survarium.constants.UiSound;
   import survarium.modes.RoundFade;
   import survarium.modes.ModeNotice;
   import survarium.modes.RevealNotice;
   import survarium.modes.ModeIntroText;
   import survarium.modes.WarFaction;
   import survarium.player.KitPanel;
   import survarium.player.ProfileSelector;
   import flash.utils.getTimer;
   import survarium.controls.KeptLayer;
   import survarium.controls.QuickSlots;
   import survarium.controls.ResearchUnits;
   import survarium.controls.ResearchCountdownLayout;
   import survarium.controls.TopRow;
   import survarium.controls.VoiceSpeakers;
   import survarium.core.Icon;
   import survarium.data.IconContainer;
   import survarium.data.ItemDescriptor;
   import survarium.data.LocalizationData;
   import survarium.interfaces.IItemFactory;
   import survarium.item.ItemFactory;
   
   [SWF(backgroundColor="#666666")]
   public class HUD extends MovieClip
   {
      
      public var chat:SrvGameChat;
      
      public var minimap:SrvMinimap;
      
      public var crosshair:SrvCrosshair;
      
      public var ammoInd:SrvAmmoIndicator;
      
      public var hud_overlay:SrvHudOverlay;
      
      public var damageDebug:SrvDebugDamage;
      
      public var quick_slots:SrvQuickSlots;
      
      public var combatLog:SrvCombatLogList;
      
      public var damageInd:SrvDamageIndicator;
      
      public var oxygen_count:SrvOxygenContainer;
      
      public var warning_indicator:SrvAsyncSymbol;
      
      public var connectionInfo:SrvWarningMessage;
      
      public var container_icon:SrvContainerSymbol;
      
      public var progress_indicator:SrvMatchProgress;
      
      public var pregameInfo:SrvContextInfoPregame;
      
      public var questList:HudQuestsTileList;
      
      public var questTaskList:HudTasksTileList;
      
      public var contextInfo3:SrvContextMessage3;
      
      public var contextInfo2:SrvContextMessage;
      
      public var contextInfo:SrvContextInfo;
      
      public var player_list:SrvPlayerList;

      // A player's menu on the Tab list's rows (Ctrl's cursor, exe patch 86).
      private var _rowMenu:PlayerRowMenu;
      
      public var critInd:SrvCriticalIndicator;
      
      public var playerInfo:MovieClip;
      
      public var gameInfo:MovieClip;
      
      public var layout:Layout;
      
      private var _kitPanel:KitPanel;
      
      private var _profilePanel:MovieClip = new HUDProfileSelector();
      
      // Whether the player is typing in the chat: focus_chat(true) to focus_chat(false). Not the
      // input's `visible`, which the chat's timeline starts true until the chat is first closed.
      private var _chatTyping:Boolean = false;

      private var _artefactOfferKey:String = "";
      // The offer text's value (%1$s): the dropped gun's name for patch 85's pickup.
      private var _artefactOfferValue:String = "";
      private var _nativeContext:Object = {text:"",value:0,visible:true};

      // One owner for the existing collection widget. Native context updates
      // may arrive after the carry hint; retain them without erasing its text.
      public function show_artefact_offer(key:String, value:String = "") : void
      {
         this._artefactOfferKey = key == null ? "" : key;
         this._artefactOfferValue = value == null ? "" : value;
         this.refresh_context();
      }

      private function refresh_context() : void
      {
         if(!this.contextInfo) return;
         var freeze:Boolean = this._gameType == 12 && this._freezeContext != null;
         var prompt:MissionPrompt = this.mission.prompt;
         var prompted:Boolean = prompt != MissionPrompt.NONE;
         var context:Object = freeze ? this._freezeContext
            : prompted ? {text:prompt.text(MissionNow.ms()),value:prompt.done(MissionNow.ms())} : this._nativeContext;
         var offer:Boolean = !freeze && this._artefactOfferKey.length != 0;
         // An artefact offer waits under the kits; Freeze Tag's line does not: the pause shows its
         // kits and its countdown at once (the owner, 2026-11-22: "timer in freeze tag disappeared
         // when round is finished").
         this.contextInfo.visible = offer || prompted ? !this._chatTyping && !this._profilePanel.visible
            : freeze ? !this._chatTyping : context.visible;
         // in a mission no prompt is drawn over the Tab sheet
         if(this._gameType == this.GAME_MODE_MISSION && this.player_list.visible) this.contextInfo.visible = false;
         if(!this.contextInfo.visible) return;
         var value:int = offer ? 0 : context.value;
         var frame:int = value == 0 ? 1 : 2;
         if(this.contextInfo.currentFrame != frame) this.contextInfo.gotoAndStop(frame);
         if(offer) this.contextInfo.contextText.text = LocalizationData.format(this._artefactOfferKey, this._artefactOfferValue);
         else this.contextInfo.contextText.text = context.text;
         if(value != 0)
         {
            // Freeze Tag's bar is as long as the native use's ("Progress: 100%"), not its sentence.
            this.contextInfo.progress_indicator.width = freeze ? FREEZE_BAR_WIDTH : this.contextInfo.contextText.textWidth + 10;
            this.contextInfo.progress_indicator.set_progress(value);
         }
      }
      
      private var _itemFactory:IItemFactory = new ItemFactory();
      
      public var itemDescriptor:ItemDescriptor;
      
      protected const hitmarkContainer:Sprite = new Sprite();
      
      protected const effects:Array = [];
      
      protected const effectsDepth:Array = [];
      
      protected const effectsDict:Dictionary = new Dictionary();
      
      protected const effectContainer:Sprite = new Sprite();

      // The view fading over the respawn countdown (DeathEyes, docs/notes/death-eyes.md): on the
      // stage between the screen effects and the root, so the kits and the countdown are over it.
      protected const deathEyes:DeathEyes = new DeathEyes();

      // Artifact Hunt's black between rounds (RoundFade): on the stage over the death screen's
      // fading, under the root, so the round's countdown is over it.
      public const roundFade:RoundFade = new RoundFade();
      
      protected const BLOOD_EFFECT:uint = 0;
      
      protected const BLOOD_DRIP1:uint = 1;
      
      protected const BLOOD_DRIP2:uint = 2;
      
      protected const BLOOD_DRIP3:uint = 3;
      
      protected const GRENADE_EFFECT:uint = 4;
      
      protected var ammo_size_last:int = -1;
      
      protected var tempo:Number = 0;
      
      protected var _timeout:int = -1;
      
      protected var _lastMessage:String = "";
      
      protected var _context_distance:Number = 0;
      
      protected var _last_rotation:Number = -1;
      
      protected var _reflow:Boolean = false;
      
      protected var _artifacts:uint = 0;
      
      protected var _warningTimeout:uint;
      
      protected var _contextTimeout:uint;
      
      protected var _contextTimeout2:uint;
      
      protected var _gameType:uint = 0;
      
      private var textIndex:int = 0;
      
      private var _fps:uint;
      
      private var _latency:uint;
      
      private var _lowFps:Boolean;
      
      private var _lowLatency:Boolean;
      
      protected var indexOfLevel:uint = 0;
      
      protected var tabMinimap:Minimap;
      
      protected var _pointsTimer:Timer = new Timer(3000);
      
      protected const GAME_MODE_TEAMDEATHMATCH:uint = 4;
      
      // Research (mode 5): the teams' points in Team Deathmatch's bars
      // (progress_indicator's frame 5) and the units under them.
      protected const GAME_MODE_RESEARCH:uint = 5;

      // Free for all (mode 8, docs/notes/ffa.md): the Tab list one ranking (PlayerList.ranked); in the
      // top bar, the match timer without Team Deathmatch's counters (FfaProgress).
      protected const GAME_MODE_FREE_FOR_ALL:uint = 8;

      private var _ffaProgress:FfaProgress = new FfaProgress();

      // Catch the Artifact (mode 19, docs/notes/catch-the-battery.md "The hud and the messages"): a
      // free-for-all's Tab list and chat, ranked by held time (catch_battery_held), and its top bar: the
      // match timer alone (FfaProgress; the owner, 2026-12-02: "there should be no count on top"),
      // under it each lying artefact's return (catchRow); the lying artefacts on both minimaps and
      // each carrier's dot, in Artifact Hunt's look; from the last root.catch_battery_update (_catch)
      // and the time since.
      protected const GAME_MODE_CATCH_BATTERY:uint = 19;

      public var catchRow:CatchBatteryRow;

      protected var _catch:CatchBatteryState = null;

      // Arms Race (mode 20, docs/notes/arms-race.md "The player's screens"): a free-for-all's Tab list and
      // chat, ranked by the ladder's kills (arms_race_kills, shown in the score column), and its top bar:
      // the match timer alone (FfaProgress).
      protected const GAME_MODE_ARMS_RACE:uint = 20;

      // A mission (mode 200, docs/notes/mission_panel.md): nothing of the match's progress shows, neither
      // a score nor its clock; what the player needs to know the mission's panel says.
      protected const GAME_MODE_MISSION:uint = 200;

      // Artifact Hunt (mode 13, docs/notes/artefact_hunt.md "HUD calls"): the teams' points in Team
      // Deathmatch's bars as Research's, the artefact under them (huntRow), the bases, the artefact and
      // the carrier on the minimaps, the round's fade (roundFade); all of it
      // from the last root.artefact_hunt_update (_hunt) and the time since.
      protected const GAME_MODE_ARTEFACT_HUNT:uint = 13;

      public var huntRow:ArtefactHuntRow;

      protected var _hunt:ArtefactHuntState = null;
      
      public var researchUnits:ResearchUnits;

      private var _researchCountdowns:ResearchCountdownLayout;

      // The chat's lower edge over the foot of the screen, where no talk stands higher.
      private static const CHAT_FOOT:Number = 150;
      // How wide the chat's lines get beside an open talk, clear of who speaks.
      private static const CHAT_BESIDE_TALK:Number = 380;

      // What a mission tells the player, over the match screen.
      public var mission:MissionPanel;

      // Voice chat: the teammates talking now (srp_voice_talking).
      public var voiceSpeakers:VoiceSpeakers;

      // The units' place in the indicator's own space (placeTopRow).
      protected var _researchX:Number = 0;

      protected var _researchY:Number = ResearchUnits.TOP;
      
      protected var grid_sprite:Sprite = new Sprite();
      
      protected var _superHeight:uint = 1080;
      
      protected var _superWidth:uint = 1920;
      
      protected var scaleFactor:Number;
      
      public function HUD()
      {
         super();
         // The game's root has its stage at once; a Ruffle harness's loaded movie is put on the
         // stage after (scripts/artefact-hunt-hud).
         if(stage)
         {
            this.start(true);
         }
         else
         {
            addEventListener(Event.ADDED_TO_STAGE,this.onAddedToStage);
         }
      }

      private function onAddedToStage(e:Event) : void
      {
         removeEventListener(Event.ADDED_TO_STAGE,this.onAddedToStage);
         this.start(false);
      }

      // The game's root hides the stage until its first render (Scaleform's stage has `visible`; a
      // Flash stage, the harness's, has not).
      private function start(game:Boolean) : void
      {
         trace("initHUD",name,rotation,numChildren);
         if(game)
         {
            stage.visible = false;
         }
         this.init();
         this.setlayout();
         this.placeMinimap();
         this.onResize(null);
         if(game)
         {
            addEventListener(Event.RENDER,this.onInitRender);
         }
      }
      
      // The match's own tutorial: the exe hides it at each match's start (0x27AE59).
      public function show_tutorial_slide(bool:Boolean, index:uint) : void
      {
      }
      
      public function create_bitmap_data() : void
      {
         var bitmapData:BitmapData = new BitmapData(256,256);
      }
      
      private function onInitRender(e:Event) : void
      {
         removeEventListener(Event.RENDER,this.onInitRender);
         stage.visible = true;
      }
      
      private function init() : void
      {

         var style:StyleSheet = new StyleSheet();
         var styleObject:Object;
         styleObject = new Object();
         styleObject.color = "#b3ea97";
         style.setStyle("current",styleObject);
         styleObject = new Object();
         styleObject.color = "#079DD5";
         style.setStyle("blue",styleObject);
         styleObject = new Object();
         styleObject.color = "#D79342";
         style.setStyle("yellow",styleObject);
         styleObject = new Object();
         styleObject.color = "#5b6261";
         style.setStyle("gray",styleObject);
         styleObject = new Object();
         styleObject.color = "#F2C98F";
         style.setStyle("beige",styleObject);
         styleObject = new Object();
         styleObject.color = "#4A4C4B";
         style.setStyle("descr",styleObject);
         styleObject = new Object();
         styleObject.color = "#FEE2B2";
         style.setStyle("highlight",styleObject);
         styleObject = new Object();
         styleObject.color = "#e9b838";
         style.setStyle("gold",styleObject);
         styleObject = new Object();
         styleObject.color = "#FEE2B2";
         style.setStyle("beige_bright",styleObject);
         styleObject = new Object();
         styleObject.color = "#5b6261";
         styleObject.size = 2;
         styleObject.fontSize = 2;
         style.setStyle("small",styleObject);
         styleObject = new Object();
         styleObject.color = "#5c7d47";
         style.setStyle("green",styleObject);
         styleObject = new Object();
         styleObject.color = "#cf4242";
         style.setStyle("red",styleObject);
         styleObject = new Object();
         styleObject.color = "#BCCBCB";
         style.setStyle("white",styleObject);
         styleObject = new Object();
         styleObject.color = "#8B8B8B";
         style.setStyle("gray_highlight",styleObject);
         MainScene.textStyleSheet = style;
         // The screen effects (add_effect: the pain's red edges, the blood drips, the grenade's flash)
         // are the scene's, not the interface (the owner, 2026-10-24): on the stage below the hud's
         // root, placed over the screen as the root is scaled (placeEffects), so hiding the
         // interface (the root) leaves them.
         this.effectContainer.mouseEnabled = this.effectContainer.mouseChildren = false;
         this.layUnderRoot();
         _keptLayer = new KeptLayer(this,this.keepLaidOut);
         _forcedView = new ForcedView(this._keptLayer,this.keptWhenForced,this.keptOnTab,this.keptWhileTyping,
                                      this.holdChatHistory);
         _roomHistory = new RoomHistory(this.showRoomLine);
         this.followRoomHistory();
         this.layOverRoot();
         _stageLayer = new Sprite();
         this._stageLayer.name = "stageLayer";
         super.addChild(this._stageLayer);
         addChild(this.hitmarkContainer);
         playerInfo = new HUDPlayerInfo() as MovieClip;
         hud_overlay = new SrvHudOverlay();
         addChild(this.hud_overlay);
         damageInd = new SrvDamageIndicator();
         addChild(this.damageInd);
         this.damageInd.setHitmarkContainer(this.hitmarkContainer as Sprite);
         critInd = this.playerInfo.criticalInd;
         this.damageInd.setCriticalIndicator(this.critInd);
         minimap = new SrvMinimap();
         addChild(this.minimap);
         oxygen_count = new SrvOxygenContainer();
         addChild(this.oxygen_count);
         warning_indicator = new SrvAsyncSymbol();
         addChild(this.warning_indicator);
         quick_slots = new SrvQuickSlots();
         addChild(this.quick_slots);
         _slotCharge = new HoldCharge();
         this.quick_slots.addChild(this._slotCharge);
         ammoInd = this.playerInfo.ammoInd;
         addChild(this.playerInfo);
         questList = new HudQuestsTileList();
         addChild(this.questList);
         questTaskList = new HudTasksTileList();
         this.questTaskList.tileList.visible = false;
         addChild(this.questTaskList);
         this.questTaskList.visible = false;
         chat = new SrvGameChat();
         addChild(this.chat);
         combatLog = new SrvCombatLogList();
         addChild(this.combatLog);
         container_icon = new SrvContainerSymbol();
         addChild(this.container_icon);
         progress_indicator = new SrvMatchProgress();
         addChild(this.progress_indicator);
         // Beside the indicator, not in it (the layout centres the indicator by
         // its whole width), following it every frame of a Research match (followIndicator).
         researchUnits = new ResearchUnits();
         this.researchUnits.visible = false;
         addChild(this.researchUnits);
         huntRow = new ArtefactHuntRow(new DefaultLabel3().textField,new SrvContextInfoPregame().contextText,
            function():DisplayObject { return progress_indicator.match_time_2_tdm; });
         addChild(this.huntRow);
         catchRow = new CatchBatteryRow(new DefaultLabel3().textField);
         addChild(this.catchRow);
         voiceSpeakers = new VoiceSpeakers();
         addChild(this.voiceSpeakers);
         pregameInfo = new SrvContextInfoPregame();
         addChild(this.pregameInfo);
         // The stock "premium players in the match" box: srp has no premium (the owner, 2026-11-09)
         this.pregameInfo.premiumMembers.parent.removeChild(this.pregameInfo.premiumMembers);
         this._modeNotice = new ModeNotice(this.pregameInfo.contextText);
         addChild(this._modeNotice);
         // in the countdown's font, which every language's letters are embedded in
         this._allyHeader = new FactionHeader(this.pregameInfo.contextText);
         this._enemyHeader = new FactionHeader(this.pregameInfo.contextText);
         damageDebug = new SrvDebugDamage();
         addChild(this.damageDebug);
         this.damageDebug.visible = false;
         crosshair = new SrvCrosshair();
         addChild(this.crosshair);
         _aimCharge = new HoldCharge();
         this.crosshair.addChild(this._aimCharge);
         connectionInfo = new SrvWarningMessage();
         addChild(this.connectionInfo);
         contextInfo3 = new SrvContextMessage3();
         addChild(this.contextInfo3);
         _message = new ShortMessage(this.contextInfo3);
         _freezeNotice = new ShortMessage(new SrvContextMessage3());
         addChild(this._freezeNotice.clip);
         contextInfo2 = new SrvContextMessage();
         addChild(this.contextInfo2);
         contextInfo = new SrvContextInfo();
         addChild(this.contextInfo);
         player_list = new SrvPlayerList();
         addChild(this.player_list);
         mission = new MissionPanel(this.pregameInfo.contextText,new DefaultLabel3().textField,
            this.minimap,this.player_list,this.stepAside,this.refresh_context);
         addChild(this.mission);
         this.mission.keepClear(this.contextInfo);
         this.mission.chatLines = this.chat.messageContainer;
         addChildAt(this.mission.tab,getChildIndex(this.player_list));
         stage.addChild(this.mission.scene);
         _rowMenu = new PlayerRowMenu(this.player_list.players);
         this.player_list.addChild(this._rowMenu);
         gameInfo = new GameInfo();
         this._stageLayer.addChild(this.gameInfo);
         this.gameInfo.x = 20;
         this.gameInfo.y = 8;
         _perfReadout = new PerfReadout();
         this._stageLayer.addChild(this._perfReadout);
         addChild(this._profilePanel);
         this._profilePanel.profileSelector.tabPage.addEventListener(MouseEvent.MOUSE_OVER,this.onProfileChanged);
         this._profilePanel.profileSelector.tabPage.addEventListener(MouseEvent.MOUSE_OUT,this.onProfileChanged);
         itemDescriptor = new ItemDescriptor("InventoryItems");
         this._itemFactory.registerItemDescriptor(this.itemDescriptor);
         this._kitPanel = new KitPanel(this._itemFactory);
         this._profilePanel.addChild(this._kitPanel);
         this._kitPanel.y = 4 - KitPanel.HEIGHT;
         tabMinimap = this.player_list.minimap;
         this.tabMinimap.centerPlayer = false;
         this.minimap.addEventListener(Minimap.MAP_LOADED,this.onMinimapLoaded);
         this.tabMinimap.addEventListener(Minimap.MAP_LOADED,this.onMinimapLoaded);
         var _iconContainer:IconContainer = new IconContainer("inventoryitems",171,83,new hudItems(),true,0,0,0,false);
         this.quick_slots.registerIconContainer(_iconContainer);
         var grayBitmaps:Dictionary = new Dictionary();
         for(var i:uint = 0; i < 10; i++)
         {
            var index:uint;
            var icon:Icon;
            var newIcon:Icon;
            index = i;
            icon = _iconContainer.getIcon(index);
            newIcon = new Icon();
            newIcon.loadImage(new Bitmap(makeGrayscale(icon.bitmap.bitmapData)));
            trace("createGray::",i,newIcon,index);
            grayBitmaps[index] = newIcon;
         }
         // the exoskeletons' backs and srp's quick-slot items (QuickSlots.SRP_HUD_ICONS) gray when used up
         for(i = 28; i < QuickSlots.SRP_FIRST_CELL + QuickSlots.SRP_HUD_ICONS.length; i++)
         {
            index = i;
            icon = _iconContainer.getIcon(index);
            newIcon = new Icon();
            newIcon.loadImage(new Bitmap(makeGrayscale(icon.bitmap.bitmapData)));
            trace("createGray::",i,newIcon,index);
            grayBitmaps[index] = newIcon;
         }
         this.quick_slots.setGrayIcons(grayBitmaps);
         this.pregameInfo.visible = false;
         this.show_profiles_selector(false);
         this.show_quests_progress(false);
         this.show_ammo(false);
         this.show_slots(false);
         this.show_game_info(false);
         this.show_crosshair(false);
         this.show_player_list(false);
         this.show_oxygen(false);
         this.show_stamina(false);
         this.contextInfo.visible = true;
         this.contextInfo2.visible = false;
         this.connectionInfo.visible = false;
         this.connectionInfo.stop();
         this.damageInd.setHP(100);
         this.damageInd.scaleX = this.stageWidth / 1280;
         this.damageInd.scaleY = this.stageHeight / 720;
         stage.addEventListener(Event.RESIZE,this.onResize);
         this.container_icon.visible = false;
         this.effects[this.BLOOD_EFFECT] = BloodEffect;
         this.effects[this.BLOOD_DRIP1] = Blood_drip1;
         this.effects[this.BLOOD_DRIP2] = Blood_drip2;
         this.effects[this.BLOOD_DRIP3] = Blood_drip3;
         this.effects[this.GRENADE_EFFECT] = GrenadeEffect;
         function makeGrayscale(bitmapData:BitmapData = null):BitmapData
         {
            var newBitmapData:BitmapData = bitmapData.clone();
            var rc:Number = 1 / 3;
            var gc:Number = 1 / 3;
            var bc:Number = 1 / 3;
            var filter:ColorMatrixFilter = new ColorMatrixFilter([rc,gc,bc,0,0,rc,gc,bc,0,0,rc,gc,bc,0,0,0,0,0,1,0]);
            newBitmapData.applyFilter(newBitmapData,newBitmapData.rect,new Point(),filter);
            return newBitmapData;
         }
         var textField:TextField = this.contextInfo.textPoints;
         textField.text = "";
         this._pointsTimer.addEventListener(TimerEvent.TIMER,this.removePoints);
      }
      
      private function onProfileChanged(e:Event) : void
      {
         var index:int;
         var enabled:Boolean;
         trace("onProfileChanged",e.target);
         if(e.target is Button)
         {
            if(e.type == MouseEvent.MOUSE_OUT)
            {
               this._kitPanel.hide();
            }
            else
            {
               index = (e.target.data.index);
               enabled = e.target.enabled;
               if(enabled)
               {
                  trace("onProfileChanged",index);
                  this._kitPanel.show(index,this._profilePanel.profileSelector.getProfileData(index));
               }
            }
         }
      }
      
      public function select_player_profile(value:uint) : void
      {
         this._profilePanel.profileSelector.selectProfile(value);
      }

      // The keys 1, 2 and 3 (exe patch 58 calls this for each going down while the cursor is
      // shown; docs/notes/match-hud-options.md): the kit of that tab, while the kits are shown
      // and the chat takes no typing (opened with its key, or its input clicked into).
      public function select_kit_key(index:uint) : void
      {
         var typing:Boolean = this._chatTyping
            || this.chat && this.chat.text_inpput && stage.focus != null && stage.focus == this.chat.text_inpput.textField;
         if(!this._profilePanel.visible || typing)
         {
            return;
         }
         this._profilePanel.profileSelector.pickByKey(index);
      }
      
      // The key that hides the interface (exe patch 62, F11; docs/notes/hide-ui-key.md). The interface
      // is the root: the hud, the crosshair, the minimap, the kits, the death screen, the kill feed,
      // the chat, the hit marks, and in _stageLayer (its last child, drawn at the stage's scale) the
      // fps line the game put on the stage. Hidden in one step; the movie goes on running, so what
      // happens meanwhile plays out unseen; the screen effects are not the root's and stay. The exe
      // asks interface_hidden on the key and calls this with the other state; a death or a respawn
      // keeps it.
      private var _stageLayer:Sprite;

      private var _interfaceHidden:Boolean;

      // A mission's short scene has the screen.
      private var _matchAway:Boolean = false;

      // Forced (Blackout, force_interface_hidden) the interface stays as forced: the key and a
      // match's reset do nothing to it; the exe's patch 65 unforces it for a match without.
      public function hide_interface(hidden:Boolean) : void
      {
         if(this._forcedView && this._forcedView.forced)
         {
            return;
         }
         this.setInterfaceHidden(hidden);
      }

      private function setInterfaceHidden(hidden:Boolean) : void
      {
         _interfaceHidden = hidden;
         visible = !hidden && !this._matchAway;
      }

      public function interface_hidden() : Boolean
      {
         return this._interfaceHidden;
      }

      // Forced hidden for a whole match (Blackout, exe patch 65; docs/notes/blackout.md): the interface
      // hidden as by the key, except what a forced match keeps (ForcedView): always the pre-match
      // countdown (keptWhenForced: the game shows it while it runs and hides it when play starts) and
      // the use prompt with its progress (contextInfo, root.set_context: the game shows it at what the
      // player can use, an artefact container or an ammo stash, and fills it while used); while
      // the Tab list is asked for (show_player_list) the list itself with its map and row menu (names
      // only: no score, showScores; the map's marked batteries as in a plain match, while the icons
      // movie keeps their markers in the world hidden), the match's time left, the chat with its
      // history, who is talking (voice chat) and, alive, the intact player-info panel (ammo and body
      // state) and quick-use slots;
      // while the game shows the kits (the death screen, before the start), the
      // kits to pick from (keptOnTab); while the player types in the chat (focus_chat),
      // the chat (keptWhileTyping). A kept part is in _keptLayer (KeptLayer: on the stage over the root,
      // placed as the root is), so the hidden root leaves it, and works there as in the root; back at its
      // place in the root when not.
      private var _keptLayer:KeptLayer;

      private var _forcedView:ForcedView;
      // Faction Wars: the match's two factions, team 0's and team 1's (srp_faction_wars_teams), null
      // before they come and in another mode; each heads its team's column of the Tab list
      // (showTeamFactions).
      private var _warTeams:Array = null;
      private var _allyHeader:FactionHeader;
      private var _enemyHeader:FactionHeader;

      // A key's hold charging, on its quick slot or round the crosshair (srp_hold_charge).
      private var _slotCharge:HoldCharge;

      private var _aimCharge:HoldCharge;
      private var _modeNotice:ModeNotice;
      // The game's short message (set_parameterized_message: contextInfo3, timed by ShortMessage), and
      // the place its caller gave it (% down the screen).
      private var _message:ShortMessage;
      private var _messageShift:uint = NOTICE_SHIFT;
      // The mode notice's bottom when they were placed (modeNoticeFloor).
      private var _messagesFloor:Number = Number.NEGATIVE_INFINITY;
      // Freeze Tag's notices, a short message of their own where the game's are (freeze_tag_reveal's
      // popups, freeze_tag_update's round and match results): which reveal popup to show, the
      // message, and the result it holds (null: none; a popup or nothing).
      private var _revealNotice:RevealNotice = new RevealNotice();
      private var _freezeNotice:ShortMessage;
      private var _freezeResult:String = null;
      private var _freezeContext:Object = null;

      private static const FREEZE_BAR_WIDTH:Number = 120;
      private var _freezeWasFrozen:Boolean = false;
      // Freeze Tag: the places frozen now (freeze_tag_rows), which the Tab list and both maps show.
      private var _frozen:MarkedPlaces = MarkedPlaces.NONE;
      // Freeze Tag: the places revealed now (freeze_tag_revealed), an enemy of them marked on the maps (showRevealed).
      private var _revealed:RevealedPlaces = RevealedPlaces.NONE;
      private var _pregameText:String = "";
      // The room's last lines: asked once a match's chat is up, again after reset (a new match);
      // shown in every match tab.
      private var _roomHistory:RoomHistory;

      private function showRoomLine(value:Object) : void
      {
         this.chat.addRoomLine(value);
      }

      // Each frame until the room's last lines are asked for (its tries sent): no frame runs after.
      private function onRoomHistoryFrame(event:Event) : void
      {
         this._roomHistory.update(getTimer(),this.chat != null && this.chat.introductionReady(),
            this.chat != null ? this.chat.send_function : null);
         this.followRoomHistory();
      }

      private function followRoomHistory() : void
      {
         if(this._roomHistory.pending)
            addEventListener(Event.ENTER_FRAME,this.onRoomHistoryFrame);
         else
            removeEventListener(Event.ENTER_FRAME,this.onRoomHistoryFrame);
      }

      // Each frame the mode notice shows (its countdown, then its reading time): its end, and its place
      // under the countdown or the match timer. The rest of the match, no frame runs anything for it.
      private function onIntroductionFrame(event:Event) : void
      {
         this._modeNotice.update(getTimer(),false,
            this.pregameInfo != null && this.pregameInfo.visible);
         this.followModeNotice();
      }

      // After each change of the notice: shown, it is placed now and every frame until it ends.
      // The top of what goes under the match timer: the pregame countdown's and the timer's bottom.
      private function underTimer() : Number
      {
         var bottom:Number = this.pregameInfo != null && this.pregameInfo.visible ?
            this.pregameInfo.getBounds(this).bottom : 0;
         var timer:DisplayObject = this.matchTime() as DisplayObject;
         if(timer != null)
            bottom = Math.max(bottom,timer.getBounds(this).bottom);
         // Catch the Artifact's lying artefact under the timer: the notice goes below it.
         var row:DisplayObject = this.topRow() as DisplayObject;
         if(row != null && row.visible)
            bottom = Math.max(bottom,row.getBounds(this).bottom);
         return bottom;
      }

      private function followModeNotice() : void
      {
         if(!this._modeNotice.shown)
         {
            removeEventListener(Event.ENTER_FRAME,this.onIntroductionFrame);
            return;
         }
         this._modeNotice.place(this.stageWidth,this.underTimer());
         if(this.modeNoticeFloor() > this._messagesFloor && (this._message.text != null || this._freezeNotice.text != null))
            this.placeShortMessages();
         addEventListener(Event.ENTER_FRAME,this.onIntroductionFrame);
      }

      // Exe patch 214, at each match's start after reset: whether this match shows its mode's notice
      // (the account's first three matches of the mode; never in a replay). Until told, a notice waits.
      public function mode_notice(shown:Boolean) : void
      {
         this._modeNotice.tell(shown);
      }

      public function force_interface_hidden(forced:Boolean, factionWars:Boolean = false) : void
      {
         this._forcedView.forced = forced;
         this.showScores();
         this.setInterfaceHidden(forced);
         this.minimap.factionWars = this.tabMinimap.factionWars = factionWars;
         this._modeNotice.cancel(factionWars ? "blackout" : "faction_wars");
         if(forced)
            this._modeNotice.begin(factionWars ? "faction_wars" : "blackout");
         else
            this._modeNotice.cancel("blackout");
         this.followModeNotice();
         this.set_pregame(this._pregameText);
         // a Faction Wars match's factions follow (exe patch 65), each match's anew
         this._warTeams = null;
         this.showTeamFactions();
      }

      // Exe patch 65, right after force_interface_hidden in a Faction Wars match: its two factions,
      // team 0's and team 1's (srp's entry of the match's options).
      public function srp_faction_wars_teams(team0:uint, team1:uint) : void
      {
         this._warTeams = [WarFaction.of(team0),WarFaction.of(team1)];
         this.showTeamFactions();
      }

      // Faction Wars: the Tab list's columns headed by the teams' factions (the owner, 2026-12-17:
      // "icon for your team is your faction + name and icon for enemy team above their names left
      // bound is their faction name + icon"): ours the one our kits carry, theirs the match's other.
      // Both or neither: the teams' names otherwise.
      private function showTeamFactions() : void
      {
         var selector:ProfileSelector = this._profilePanel.profileSelector;
         var ours:int = this.minimap.factionWars && this._warTeams != null ? selector.factionId : Faction.NONE;
         var theirs:int = Faction.NONE;
         if(ours != Faction.NONE)
         {
            var at:int = this._warTeams.indexOf(ours);
            theirs = at == -1 ? Faction.NONE : int(this._warTeams[1 - at]);
         }
         var headed:Boolean = theirs != Faction.NONE;
         this._allyHeader.show(headed ? ours : Faction.NONE);
         this._enemyHeader.show(headed ? theirs : Faction.NONE);
         this.player_list.players.headColumns(this._allyHeader,this._enemyHeader);
      }

      public function interface_forced() : Boolean
      {
         return this._forcedView.forced;
      }

      private function keptWhenForced() : Array
      {
         return [this.pregameInfo,this.contextInfo,this._modeNotice];
      }

      // The Tab list with either view, in the root's order: the chat under it, the kits over it; who
      // is talking (voice chat) only here in a forced match (the owner, 2026-11-11: "we need to also
      // show in blackout only when tabbed that someone is speaking").
      private function keptOnTab() : Array
      {
         if(this._profilePanel.visible)
         {
            return [this.matchTime(),this.chat,this.voiceSpeakers,this.player_list,this._profilePanel];
         }
         // Ammo and the body doll share a size-dependent, bottom-right layout.
         // Keep their owner intact: removing either child changes its bounds
         // and a reflow can push the other child beyond the viewport.
         return [this.playerInfo,this.quick_slots,this.matchTime(),this.chat,this.voiceSpeakers,this.player_list];
      }

      private function keptWhileTyping() : Array
      {
         return [this.chat];
      }

      // The chat's last lines held on screen (Tab's history), or let fade again as the chat does.
      private function holdChatHistory(hold:Boolean) : void
      {
         if(!this.chat || !this.chat.messageContainer)
         {
            return;
         }
         if(hold)
         {
            this.chat.messageContainer.showLastMessages();
            this.chat.messageContainer.stopHideout();
         }
         else
         {
            this.chat.messageContainer.resumeHideout();
         }
      }

      // A part the hud's layout places (its layoutData: the countdown, the quick-use slots) stays
      // its: placed by the same rule in the kept layer as in the root (the layer is placed as the
      // root), at every resolution and interface scale, also when it was kept before the layout's
      // first reflow (a match's start).
      private function keepLaidOut(part:DisplayObject) : void
      {
         if(this.layout != null && part is Sprite && Sprite(part)["layoutData"] != null)
         {
            this.layout.manage(Sprite(part));
         }
      }

      // _stageLayer stays the root's last child, whatever is added or moved to the top later.
      override public function addChild(child:DisplayObject) : DisplayObject
      {
         super.addChild(child);
         this.keepStageLayerOnTop();
         return child;
      }

      override public function addChildAt(child:DisplayObject, index:int) : DisplayObject
      {
         super.addChildAt(child,index);
         this.keepStageLayerOnTop();
         return child;
      }

      override public function setChildIndex(child:DisplayObject, index:int) : void
      {
         super.setChildIndex(child,index);
         this.keepStageLayerOnTop();
      }

      private function keepStageLayerOnTop() : void
      {
         if(this._stageLayer != null && this._stageLayer.parent == this && getChildIndex(this._stageLayer) != numChildren - 1)
         {
            super.setChildIndex(this._stageLayer,numChildren - 1);
         }
      }

      // The screen's layers under the root, and the one over it.
      private function layUnderRoot() : void
      {
         stage.addChildAt(this.effectContainer,stage.getChildIndex(this));
         stage.addChildAt(this.deathEyes,stage.getChildIndex(this));
         stage.addChildAt(this.roundFade,stage.getChildIndex(this));
      }

      private function layOverRoot() : void
      {
         stage.addChildAt(this._keptLayer,stage.getChildIndex(this) + 1);
      }

      // A mission's short scene (docs/notes/mission_panel.md; exe patch 616): `on` while its players are held,
      // `black` 0 to 1. Nothing of the match shows meanwhile: the root is hidden and the layers beside it are
      // taken off the stage, each keeping what it shows for when it comes back.
      public function mission_scene(on:Number, black:Number) : void
      {
         var away:Boolean = on != 0;
         this.mission.showScene(away,black);
         if(away == this._matchAway)
         {
            return;
         }
         this._matchAway = away;
         visible = !away && !this._interfaceHidden;
         if(away)
         {
            stage.removeChild(this.effectContainer);
            stage.removeChild(this.deathEyes);
            stage.removeChild(this.roundFade);
            stage.removeChild(this._keptLayer);
         }
         else
         {
            this.layUnderRoot();
            this.layOverRoot();
         }
      }

      // The screen effects' place: the screen at 1280x720 in the hud's units, seen from the stage.
      private function placeEffects() : void
      {
         var place:Matrix = new Matrix(this.stageWidth / 1280,0,0,this.stageHeight / 720,0,0);
         place.concat(this.transform.matrix);
         this.effectContainer.transform.matrix = place;
      }

      public function setup_player_profiles(value:Array) : void
      {
         var i:uint;
         trace("setup_player_profiles",value ? value.length : null);
         if(value)
         {
            for(i = 0; i < value.length; i++)
            {
               value[i].enabled = value[i].state == ProfileState.COMPLETE;
            }
         }
         this._profilePanel.profileSelector.setupProfiles(value);
         this._kitPanel.x = this._profilePanel.profileSelector.x + ((value ? value.length : 0) * 187 - KitPanel.WIDTH) / 2;
         if(this.minimap.factionWars)
            this.set_pregame(this._pregameText);
         this.showTeamFactions();
      }
      
      // The exe's answer to the kit panel (patch 530): the kit's pockets and containers, how many of the
      // artefacts are its own, and their dictionary ids, 0 for none.
      public function srp_kit_preview(kit:uint, pockets:uint, containers:uint, own:uint, ... artefacts) : void
      {
         this._kitPanel.preview(kit,pockets,containers,own,artefacts);
      }
      
      private function toggleMinimap() : void
      {
         ++this.indexOfLevel;
         if(this.indexOfLevel == 7)
         {
            indexOfLevel = 1;
         }
         this.set_minimap_props({map:"level_0" + this.indexOfLevel.toString()});
      }
      
      public function set_localization_data(value:Object) : void
      {
         LocalizationData.setData(value);
         // The texts again when the key bindings change (exe patch 212): a shown offer names the key now.
         this.refresh_context();
         this.set_pregame(this._pregameText);
         this.mission.textsChanged();
      }
      
      public function show_profiles_selector(value:Boolean) : void
      {
         this._profilePanel.visible = value;
         this._kitPanel.hide();
         // an offer waits under the kits (the exe tells it only when it changes)
         this.refresh_context();
         // A death/respawn switches the Tab view even while Tab stays held.
         // The game's show_player_list only invokes the movie when Tab changes.
         this._forcedView.refresh();
      }
      
      public function set_game_stats(state:uint, fps:uint, latency:uint, lowFps:Boolean = false, lowLatenxy:Boolean = false) : void
      {
         this.updateStatsWarning(state);
         this.set_fps_stats(fps,lowFps);
         this.set_latency_stats(latency,lowLatenxy);
      }
      
      public function set_fps_stats(value:uint, isLow:Boolean) : void
      {
         var color:uint;
         var textFieldFps:TextField;
         if(this._fps != value)
         {
            _fps = value;
            textFieldFps = this.gameInfo.container.textFieldFps;
            color = isLow ? 16711680 : 16777215;
            if(textFieldFps.textColor != color)
            {
               textFieldFps.textColor = color;
            }
            textFieldFps.text = this._fps.toString();
         }
      }
      
      public function set_latency_stats(value:uint, isLow:Boolean) : void
      {
         var color:uint;
         var textFieldPing:TextField;
         if(this._latency != value)
         {
            _latency = value;
            textFieldPing = this.gameInfo.container.textFieldPing;
            color = isLow ? 16711680 : 16777215;
            if(textFieldPing.textColor != color)
            {
               textFieldPing.textColor = color;
            }
            textFieldPing.text = this._latency.toString();
         }
      }
      
      public function updateStatsWarning(state:uint) : void
      {
         var frame:uint = state;
         if(this.gameInfo.icon.currentFrame != frame)
         {
            this.gameInfo.icon.gotoAndStop(frame);
         }
      }
      
      public function set_quests_alpha(value:Number) : void
      {
         this.questList.alpha = value;
      }
      
      // The minimap's position, the exe's setting (Settings, user.cfg's minimap_position): BOTTOM
      // until the exe says. The exe may say before or after a match's map loads (setProps): the
      // minimaps' visibility is the HUD's alone, from this and their maps (placeMinimap).
      private var _minimapPosition:int = MinimapPosition.BOTTOM;

      public function set_minimap_position(value:uint) : void
      {
         _minimapPosition = MinimapPosition.parse(value);
         this.placeMinimap();
      }

      // Runs on every position and every map loaded. The minimap shows with a map, unless hidden;
      // hidden keeps the last place. The Tab map shows with a map (its list shows it on Tab).
      private function placeMinimap() : void
      {
         if(this._minimapPosition != MinimapPosition.HIDDEN)
         {
            this.minimap.layoutData.alignV = this._minimapPosition == MinimapPosition.TOP ? "top" : "bottom";
            this.minimap.layoutData.offsetV = this._minimapPosition == MinimapPosition.TOP ? 36 : -36;
            if(this.layout)
            {
               this.layout.reflow();
            }
         }
         this.minimap.visible = this.minimap.hasMap && this._minimapPosition != MinimapPosition.HIDDEN;
         this.mission.mapOnTop = this.minimap.visible && this._minimapPosition == MinimapPosition.TOP;
         this.minimap.held = this._minimapPosition == MinimapPosition.HIDDEN;
         this.tabMinimap.visible = this.tabMinimap.hasMap;
      }

      private function onMinimapLoaded(e:Event) : void
      {
         this.placeMinimap();
      }
      
      public function set_quests_progress(value:Array) : void
      {
         trace("hud_quests::set_quests_progress",value);
         var list:TileList = this.questList.tileList as TileList;
         var listTasks:TileList = this.questTaskList.tileList as TileList;
         var size:Number = value.length * list.rowHeight + 10;
         list.height = size;
         list.width = list.columnWidth;
         list.dataProvider = new DataProvider(value);
         list.validateNow();
         var tasks:Array = new Array();
         var l:uint = value.length;
         for(var i:uint = 0; i < l; i++)
         {
            var objTasks:Array;
            var lt:uint;
            var str:String;
            var j:uint;
            objTasks = value[i].tasks;
            if(objTasks == null)
            {
               trace("PUSH_AT",i);
               tasks.push("");
            }
            else
            {
               lt = objTasks.length;
               str = "";
               for(j = 0; j < lt; j++)
               {
                  str += objTasks[j].text;
                  if(j + 1 != lt)
                  {
                     str += Util.styledChar("\n   \n","small");
                  }
               }
               tasks.push(str);
            }
         }
         trace("createTasks::",tasks,"size:",size);
         listTasks.height = size;
         listTasks.dataProvider = new DataProvider(tasks);
         listTasks.visible = tasks.length > 0;
         listTasks.validateNow();
         this.combatLog.layoutData.offsetV = this.questList.layoutData.offsetV + size + 20;
         if(this.layout)
         {
            this.layout.reflow();
         }
      }
      
      public function show_quests_progress(value:Boolean) : void
      {
         trace("hud::show_quests_progress",value);
         this.questList.visible = value;
      }
      
      private function setlayout() : void
      {
         var borderOffset:uint = 56;
         this.warning_indicator.layoutData = new LayoutData();
         this.warning_indicator.layoutData.alignV = "bottom";
         this.warning_indicator.layoutData.alignH = "right";
         this.warning_indicator.layoutData.offsetV = -180;
         this.warning_indicator.layoutData.offsetH = -23;
         this.questList.layoutData = new LayoutData();
         this.questList.layoutData.alignV = "top";
         this.questList.layoutData.alignH = "right";
         this.questList.layoutData.offsetV = 25;
         this.questList.layoutData.offsetH = -borderOffset + 100;
         this.questTaskList.layoutData = new LayoutData();
         this.questTaskList.layoutData.alignV = "top";
         this.questTaskList.layoutData.alignH = "right";
         this.questTaskList.layoutData.offsetV = 22;
         this.questTaskList.layoutData.offsetH = -borderOffset - 70;
         this.player_list.layoutData = new LayoutData();
         this.player_list.layoutData.alignV = "center";
         this.player_list.layoutData.alignH = "center";
         this.player_list.layoutData.offsetV = -100;
         this.player_list.layoutData.offsetH = -40;
         this.contextInfo.layoutData = new LayoutData();
         this.contextInfo.layoutData.alignV = "center";
         this.contextInfo.layoutData.alignH = "center";
         this.contextInfo.layoutData.offsetV = 0;
         this.contextInfo.layoutData.offsetH = 159 + 48 + 82;
         this.contextInfo2.layoutData = new LayoutData();
         this.contextInfo2.layoutData.alignV = "center";
         this.contextInfo2.layoutData.alignH = "center";
         this.contextInfo2.layoutData.offsetV = this.stageHeight / 3;
         this.contextInfo2.layoutData.offsetH = 0;
         this.connectionInfo.layoutData = new LayoutData();
         this.connectionInfo.layoutData.alignV = "top";
         this.connectionInfo.layoutData.alignH = "center";
         this.connectionInfo.layoutData.offsetV = 145;
         this.connectionInfo.layoutData.offsetH = 0;
         this.damageDebug.layoutData = new LayoutData();
         this.damageDebug.layoutData.alignV = "center";
         this.damageDebug.layoutData.alignH = "center";
         this.damageDebug.layoutData.offsetV = this.stageHeight / 4;
         this.damageDebug.layoutData.offsetH = 0;
         this.combatLog.layoutData = new LayoutData();
         this.combatLog.layoutData.alignV = "top";
         this.combatLog.layoutData.alignH = "right";
         this.combatLog.layoutData.offsetV = 120;
         this.combatLog.layoutData.offsetH = -borderOffset;
         this.progress_indicator.layoutData = new LayoutData();
         this.progress_indicator.layoutData.alignV = "top";
         this.progress_indicator.layoutData.alignH = "center";
         this.progress_indicator.layoutData.offsetV = 56;
         this.progress_indicator.layoutData.offsetH = 230;
         // its alignV and offsetV are the position's (placeMinimap)
         this.minimap.layoutData = new LayoutData();
         this.minimap.layoutData.alignH = "left";
         this.minimap.layoutData.offsetH = borderOffset + 22;
         this.container_icon.layoutData = new LayoutData();
         this.container_icon.layoutData.alignV = "center";
         this.container_icon.layoutData.alignH = "right";
         this.container_icon.layoutData.offsetV = 0;
         this.container_icon.layoutData.offsetH = -borderOffset;
         this.playerInfo.layoutData = new LayoutData();
         this.playerInfo.layoutData.alignV = "bottom";
         this.playerInfo.layoutData.alignH = "right";
         this.playerInfo.layoutData.offsetV = -51;
         this.playerInfo.layoutData.offsetH = -borderOffset + 30;
         this.pregameInfo.layoutData = new LayoutData();
         this.pregameInfo.layoutData.alignV = "top";
         this.pregameInfo.layoutData.alignH = "center";
         this.pregameInfo.layoutData.offsetV = 10;
         this.pregameInfo.layoutData.offsetH = 0;
         this.oxygen_count.layoutData = new LayoutData();
         this.oxygen_count.layoutData.alignV = "bottom";
         this.oxygen_count.layoutData.alignH = "center";
         this.oxygen_count.layoutData.offsetV = -20;
         this.oxygen_count.layoutData.offsetH = 5;
         this.quick_slots.layoutData = new LayoutData();
         this.quick_slots.layoutData.alignV = "bottom";
         this.quick_slots.layoutData.alignH = "center";
         this.quick_slots.layoutData.offsetV = -15;
         this.quick_slots.layoutData.offsetH = 0;
         this.contextInfo3.layoutData = new LayoutData();
         this.contextInfo3.layoutData.alignV = "top";
         this.contextInfo3.layoutData.alignH = "center";
         this.contextInfo3.layoutData.offsetV = this.stageHeight / 3;
         this.contextInfo3.layoutData.offsetH = 0;
         this._freezeNotice.clip.layoutData = new LayoutData();
         this._freezeNotice.clip.layoutData.alignV = "top";
         this._freezeNotice.clip.layoutData.alignH = "center";
         this._freezeNotice.clip.layoutData.offsetV = this.stageHeight / 100 * NOTICE_SHIFT;
         this._freezeNotice.clip.layoutData.offsetH = 0;
         // At the right edge, under mid-height (the owner, 2026-11-11: "usually you want those on
         // the right"; 0.69's were on the left): under the kill feed and the container's icon, over
         // the player's info. Its rows end at its x and it has no width of its own.
         this.voiceSpeakers.layoutData = new LayoutData();
         this.voiceSpeakers.layoutData.alignV = "center";
         this.voiceSpeakers.layoutData.alignH = "right";
         this.voiceSpeakers.layoutData.offsetV = 50;
         this.voiceSpeakers.layoutData.offsetH = -borderOffset;
         this.chat.layoutData = new LayoutData();
         this.chat.layoutData.alignV = "bottom";
         this.chat.layoutData.alignH = "center";
         this.chat.layoutData.offsetH = 0;
         this.chat.layoutData.offsetV = 0;
         layout = new Layout();
         this.layout.tiedToStageSize = true;
         addChild(this.layout);
      }
      
      public function update_current_player_weapon_stats(ammo:Array, ammo_type:uint, queue_size:uint, indicator_visible:Boolean, ammo_size:uint, crosshair_visible:Boolean, crosshair_size:Number, selectedIndex:int = -1) : void
      {
         trace("update_current_player_weapon_stats",ammo_type,ammo_size,queue_size,indicator_visible,crosshair_visible,crosshair_size);
         this.ammoInd.setAmmo(ammo);
         this.ammoInd.setActiveAmmo(ammo_type);
         this.ammoInd.setQueueSize(queue_size);
         this.show_ammo(indicator_visible);
         this.ammoInd.setAmmoClip(ammo_size);
         this.show_crosshair(crosshair_visible);
         this.crosshair.setCrosshair(crosshair_size);
         if(selectedIndex != -1)
         {
            this.ammoInd.setSelectedAmmo(selectedIndex);
         }
         else
         {
            this.ammoInd.setSelectedAmmo(ammo_type);
         }
      }
      
      public function add_effect(effect_id:uint, effect_priority:uint) : void
      {
         var effect:MovieClip = new this.effects[effect_id]();
         this.effectContainer.addChild(effect);
         this.effectsDict[effect_id] = effect;
         this.effectsDepth.push({
            depth:effect_priority,
            target:effect_id
         });
         this.sortEffects();
         if(effect_id == this.BLOOD_EFFECT)
         {
            effect.gotoAndStop(0);
            effect.blendMode = BlendMode.MULTIPLY;
         }
         else if(effect_id == this.BLOOD_DRIP1)
         {
            effect.x = 131;
            effect.y = -241;
            effect.blendMode = BlendMode.MULTIPLY;
         }
         else if(effect_id == this.BLOOD_DRIP2)
         {
            effect.x = 589;
            effect.y = -565;
            effect.blendMode = BlendMode.MULTIPLY;
         }
         else if(effect_id == this.BLOOD_DRIP3)
         {
            effect.x = 1005;
            effect.y = -365;
            effect.blendMode = BlendMode.MULTIPLY;
         }
      }
      
      public function update_effect(effect_id:uint, frame_id:Number) : void
      {
         if(!this.effectsDict[effect_id])
         {
            return;
         }
         if(effect_id == this.GRENADE_EFFECT)
         {
            (this.effectsDict[effect_id] as MovieClip).update(frame_id);
         }
         else if(effect_id == this.BLOOD_EFFECT)
         {
            (this.effectsDict[effect_id] as MovieClip).update(frame_id);
         }
         else
         {
            (this.effectsDict[effect_id] as MovieClip).gotoAndStop(frame_id);
         }
      }
      
      public function remove_effect(effect_id:uint) : void
      {
         if(!this.effectsDict[effect_id])
         {
            return;
         }
         this.effectContainer.removeChild(this.effectsDict[effect_id] as MovieClip);
         delete this.effectsDict[effect_id];
         for(var i:uint = 0; i < this.effectsDepth.length; i++)
         {
            if(this.effectsDepth[i].target == effect_id)
            {
               this.effectsDepth.splice(i,1);
               break;
            }
         }
      }
      
      public function show_players_list_button(bool:Boolean, label:String) : void
      {
         this.player_list.gotoAndStop(bool ? 2 : 1);
         if(bool)
         {
            this.player_list.btn_exit.label = label;
         }
      }
      
      public function set_online_player(name:String, bool:Boolean) : void
      {
         this.player_list.players.set_online_player(name,bool);
      }
      
      public function focus_chat(bool:Boolean) : void
      {
         this._chatTyping = bool;
         // an offer waits while the chat is typed in (the exe tells it only when it changes)
         this.refresh_context();
         if(this.chat)
         {
            this.chat.ignoreFocus = true;
            this.chat.tabChildren = bool;
            if(bool)
            {
               this.chat.startEnterMessage();
            }
            else
            {
               this.chat.stopEnterMessage();
            }
         }
         this.mission.chatOpen = bool;
         // forced (Blackout): the chat shows while typed in (keptWhileTyping)
         this._forcedView.typing = bool;
      }
      
      public function set_friends_list(value:Array) : void
      {
         this.chat.setPlayers(value);
      }
      
      public function active_tab_id() : uint
      {
         return this.chat.activeTabId();
      }
      
      public function show_chat(bool:Boolean) : void
      {
         this.chat.visible = bool;
      }
      
      public function set_mode(mode:uint) : void
      {
         this.chat.setMode(mode);
      }
      
      public function finish_typing_message() : void
      {
         this.chat.submitText();
      }
      
      public function focus_tab(id:uint) : void
      {
         this.chat.focusTab(id);
      }
      
      public function add_chat_message(value:Object = null) : void
      {
         if(value)
         {
            trace("add_chat_message::");
            // The room's channel in a match: the answer to the ask for the room's last lines.
            if(this._roomHistory.receive(value))
               return;
            this.chat.got_message(value);
         }
      }
      
      public function next_tab() : void
      {
         this.chat.nextTab();
      }
      
      public function previous_tab() : void
      {
         this.chat.prevTab();
      }
      
      public function clear_channel(value:uint) : void
      {
         this.chat.clearChannel(value);
      }
      
      public function set_local_player(value:String) : void
      {
         trace("root::set_local_player::",value);
         this.chat.setLocalPlayer(value);
         this.player_list.players.set_local_name(value);
      }
      
      public function add_tab(data:Object) : void
      {
         trace("HUD::addTab::",data.name);
         this.chat.addTab(data);
      }
      
      public function remove_tab(id:uint) : void
      {
         trace("HUD::removeTab::",id);
         this.chat.removeTab(id);
      }
      
      public function set_channels(value:Array) : void
      {
         this.chat.setData(value);
      }
      
      public function start_message(value:String, timeout:uint = 100) : void
      {
         _lastMessage = value;
         if(this._timeout != -1)
         {
            clearTimeout(this._timeout);
         }
         _timeout = setTimeout(this.actualInput,timeout);
      }
      
      public function actualInput() : void
      {
         this.chat.srartMessage(this._lastMessage);
      }
      
      public function tab_channel() : void
      {
         this.chat.tab_channel();
      }
      
      public function add_blood_drip() : void
      {
      }
      
      // A key's hold charging (exe patch 258; HoldCharge): `place` the quick cell of what the hold
      // will fire (0..5), or HoldCharge.CROSSHAIR for a hold with none, and for a cell that is not drawn;
      // `permille` of the hold time gone (1..999), HoldCharge.FIRED when the hold fires, 0 for none.
      // Drawn in the quick slots' and the crosshair's own clips: shown, hidden and placed with them.
      public function srp_hold_charge(place:uint, permille:uint) : void
      {
         var cell:Rectangle = place < HoldCharge.CROSSHAIR ? this.quick_slots.cellBounds(place) : null;
         this._slotCharge.show(cell,cell != null ? permille : 0);
         this._aimCharge.show(null,cell == null ? permille : 0);
      }

      // power: a worn artefact's (phases 5 and 6), in millionths of full.
      public function set_quick_slot_activity(slot:uint, phase:uint, remaining:uint, duration:uint, power:uint = 0) : void
      {
         if(this.quick_slots.setActivity(slot,phase,remaining,duration,power) && !this._reflow)
         {
            _reflow = true;
            addEventListener(Event.RENDER,this.onRender);
         }
      }

      public function fill_slot(_p:Object) : void
      {
         if(this.quick_slots.fillSlot(_p) && !this._reflow)
         {
            _reflow = true;
            addEventListener(Event.RENDER,this.onRender);
         }
      }
      
      public function onRender(e:Event = null) : void
      {
         _reflow = false;
         removeEventListener(Event.RENDER,this.onRender);
         this.layout.reflow();
      }
      
      public function fill_slots(_p:Array) : void
      {
         this.quick_slots.fillSlots(_p);
         addEventListener(Event.RENDER,this.onRender);
      }
      
      public function set_player_hp(value:uint) : void
      {
         this.damageInd.setHP(value);
      }
      
      public function damage_fill_names(value:Array) : void
      {
         this.damageDebug.setNames(value);
      }
      
      public function part_hp(part:uint, hp:Number, hp_max:Number, affect:String = null) : void
      {
         this.damageDebug.set(part,hp,hp_max,affect);
      }
      
      public function crit_part(value:uint) : void
      {
         this.damageInd.setHP(value);
      }
      
      public function set_radiation(vv:Number) : void
      {
         this.damageInd.setRadiation(vv);
      }
      
      public function show_stamina(bool:Boolean) : void
      {
         this.playerInfo.statminaProgress.visible = bool;
      }
      
      public function set_stamina(value:Number) : void
      {
         this.playerInfo.statminaProgress.set_progress(value);
      }
      
      public function set_toxic(vv:Number) : void
      {
         this.damageInd.setToxic(vv);
      }
      
      public function set_bleeding(vv:Number) : void
      {
         this.damageInd.setBleeding(vv);
      }
      
      public function hit_player(direction:Number, amount:Number) : void
      {
         trace("hit_player::",direction,amount);
         this.on_hit({
            direction:direction,
            amount:amount
         });
      }
      
      public function show_radiation_indicator(bool:Boolean) : void
      {
      }
      
      public function play_radiation_hit(bool:Boolean = false) : void
      {
      }
      
      public function set_radiation_progress(value:uint) : void
      {
      }
      
      public function add_log_message(description:Object) : void
      {
         this.combatLog.addItem(description);
      }
      
      public function set_crosshair_size(size:Number) : void
      {
         this.crosshair.setCrosshair(size);
      }
      
      public function set_crosshair_damage(value:Number, delay:uint = 1000, killed:Boolean = false, debug:Boolean = false) : void
      {
         this.crosshair.setDamage(value,delay,killed,debug);
      }
      
      public function crosshair_enemy_hit(size:Number, delay:uint = 1000, killed:Boolean = false, debug:Boolean = false) : void
      {
         this.crosshair.setDamage(size,delay,killed,debug);
      }
      
      // The Settings' hit marker list, "Hide player scores", "Hidden crosshair", "Names on map" and "Names
      // on minimap" (exe patch 83, told at once and again at each change, as numbers;
      // docs/notes/hide-hit-markers-scores.md): the crosshair's hit markers (Crosshair.HIT_MARKERS_*: all,
      // the kill's only, none); the Tab list shows the players' names only; no aiming cross; the Tab
      // map's names shown, Alt hiding them; the corner minimap's names shown.
      public function srp_hud_options(hitMarkers:uint, hideScores:uint, hideCrosshair:uint, mapNames:uint, minimapNames:uint) : void
      {
         this.crosshair.hitMarkers = hitMarkers;
         this._scoresHidden = hideScores != 0;
         this.showScores();
         this.crosshair.crosshairHidden = hideCrosshair != 0;
         this._mapNamesAlways = mapNames != 0;
         this._minimapNames = minimapNames != 0;
         this.showMapNames();
      }

      // The performance readout (exe patch 285, Settings "Performance readout"), under the fps and ping
      // line (gameInfo), in the stage's units as that line is.
      private var _perfReadout:PerfReadout;

      // Each second while the setting is on: fps, frame time (tenths of a ms), worst frame (ms), render %,
      // game %, GPU wait %, the limit's code, and when known the video memory used and its budget (MiB).
      // With no values (the setting turned off) the readout hides.
      public function srp_perf_readout(... values) : void
      {
         this._perfReadout.x = this.gameInfo.x;
         this._perfReadout.y = this.gameInfo.getBounds(this._stageLayer).bottom + 4;
         this._perfReadout.update(values);
      }

      // "Hide player scores" (patch 83), as last told.
      private var _scoresHidden:Boolean = false;

      // The Tab list's names only: by the setting, and always in a forced match (Blackout shows no score).
      private function showScores() : void
      {
         this.player_list.players.namesOnly = this._scoresHidden || this._forcedView != null && this._forcedView.forced;
      }
      
      public function show_oxygen(bool:Boolean) : void
      {
         this.oxygen_count.visible = false;
      }
      
      public function set_oxygen(percent:uint, time:uint) : void
      {
         this.oxygen_count.set_oxygen(percent,time);
      }
      
      public function set_teams_names(team1:String, team2:String) : void
      {
         this.player_list.players.team1.text = team1;
         this.player_list.players.team2.text = team1;
      }
      
      // The rows of the game's last list.
      private var _rows:Array = [];

      // The places that a mission has told of: each is one of its own men's bodies, whose row in the Tab list is a
      // name alone (PlayerList.squadOnly).
      private var _bodies:Object = {};

      // A player's name by his place, in a mission (the exe, on each change): captions name who asked or voted.
      public function mission_player(place:uint, name:String) : void
      {
         this.minimap.namePlayer(place,name);
      }

      // A mission's body shows another man: his side (TeamSide) and name by its place (the exe, on each change).
      // The rows were made of who the places showed then; a list made later has him.
      public function mission_man(place:uint, team:uint, name:String) : void
      {
         this._bodies[place] = true;
         for each(var row:Object in this._rows)
         {
            if(row.id == place)
            {
               row.team = team;
               row.name = name;
               this.list_set_players(this._rows);
               return;
            }
         }
      }

      public function list_set_players(_players:Array) : void
      {
         this._rows = _players;
         for each(var row:Object in _players)
         {
            row.body = this._bodies[row.id] == true;
         }
         this.player_list.players.addPlayersList(_players);
         this.tabMinimap.setPlayerNames(_players);
         this.minimap.setPlayerNames(_players);
      }

      // The Tab map's names over the player icons, shown while Alt is held (the exe's patch 82 tells
      // the movie each change; docs/notes/tab-map-names.md), or with "Names on map" shown unless it is.
      // The map is the Tab list's, so they show only with it (in Blackout too, in its Tab view).
      // In a mission, holding Alt also shows the map-only optional markers in the world.
      public function show_map_names(altHeld:Boolean) : void
      {
         this._mapNamesAlt = altHeld;
         this.showMapNames();
         this.mission.altHeld = altHeld;
      }

      // Alt held (patch 82), "Names on map" and "Names on minimap" (patch 83), as last told.
      private var _mapNamesAlt:Boolean = false;
      private var _mapNamesAlways:Boolean = false;
      private var _minimapNames:Boolean = false;

      // Each map's names over its player icons (Minimap.namesShown): the Tab map's by Alt and "Names on
      // map", the corner minimap's by "Names on minimap" alone (Alt is the Tab map's).
      private function showMapNames() : void
      {
         this.player_list.minimap.namesShown = this._mapNamesAlt != this._mapNamesAlways;
         this.minimap.namesShown = this._minimapNames;
      }
      
      public function list_update_player(_player:Object) : void
      {
         this.player_list.players.updatePlayer(_player);
      }
      
      public function show_player_list(bool:Boolean) : void
      {
         if(!bool)
         {
            this._rowMenu.close();
         }
         // Forced (Blackout): the list in Tab's view (keptOnTab), the quests' tasks not.
         this.player_list.visible = bool;
         // its map draws the players only while it shows (Minimap.held)
         this.tabMinimap.held = !bool;
         this.mission.tabHeld = bool;
         this.refresh_context();
         this._forcedView.tab = bool;
         this.questTaskList.visible = bool && this.questList.visible && !this._forcedView.forced;
      }
      
      // The exe's answers to the Tab list's player menu (exe patch 86): what a place offers, and a friend
      // request or a chat mute sent or not.
      public function srp_player_menu(place:uint, addFriend:uint, mute:uint, muted:uint) : void
      {
         this._rowMenu.offered(place,addFriend != 0,mute != 0,muted);
      }

      public function srp_friend_request(place:uint, sent:uint) : void
      {
         this._rowMenu.requested(place,sent != 0);
      }

      public function srp_chat_mute(place:uint, sent:uint) : void
      {
         this._rowMenu.muted(place,sent != 0);
      }

      public function show_debug_damage(bool:Boolean) : void
      {
         if(!bool)
         {
            if(this.contains(this.damageDebug))
            {
               removeChild(this.damageDebug);
            }
         }
         else if(!this.contains(this.damageDebug))
         {
            addChild(this.damageDebug);
            this.damageDebug.visible = true;
            this.layout.reflow();
         }
         else if(!this.damageDebug.visible)
         {
            this.damageDebug.visible = true;
         }
      }
      
      // The exe's "premium players in the match" (their drop bonus): srp has no premium account.
      public function show_premium_players(value:String, prefix:String = "", postfix:String = "", bonus:uint = 20) : void
      {
      }
      
      public function show_pregame(bool:Boolean) : void
      {
         this.pregameInfo.visible = bool;
         this._modeNotice.update(getTimer(),true,bool);
         this.followModeNotice();
         this.placeResearchCountdowns();
      }
      
      public function set_pregame(value:String) : void
      {
         this._pregameText = value;
         // Announce our own faction with the countdown, including after
         // the introductory matches. No label follows a player in the world.
         var side:String = this.minimap && this.minimap.factionWars ? this._profilePanel.profileSelector.faction : null;
         if(side && value)
         {
            this.pregameInfo.contextText.multiline = true;
            value = side + "\n" + value;
         }
         ModeIntroText.pregame(this.pregameInfo.contextText,null,value);
         if(this.pregameInfo.contextText.width > 400)
         {
            this.pregameInfo.contextText.x = 0;
         }
         else
         {
            this.pregameInfo.contextText.x = (400 - this.pregameInfo.contextText.textWidth) / 2;
         }
         this.placeResearchCountdowns();
      }
      
      // The match's progress and clock at the top, as the game asks; a mission never has them (its panel has
      // the clock). The mode can be named after the game asked.
      private var _gameInfoShown:Boolean = false;

      public function show_game_info(bool:Boolean) : void
      {
         this._gameInfoShown = bool;
         this.drawGameInfo();
      }

      private function drawGameInfo() : void
      {
         this.progress_indicator.visible = this._gameInfoShown && this._gameType != this.GAME_MODE_MISSION;
      }
      
      // A line of the match server for the mission's panel (the exe's call).
      public function mission_line(line:String) : void
      {
         this.mission.hear(line);
      }

      // While the player's hands are busy in a mission (a talk, fallen, helping somebody up), what belongs to
      // the gun is away, by `alpha` (the game shows and hides these parts by `visible` meanwhile). A fallen
      // player has no prompt, the game's own neither. While a talk is on the screen (`high`: from the screen's foot to over it; 0: none) the prompt is away too, and
      // the chat stands over the talk, its messages beginning where the talk's words do (`left`). Over the card
      // that asks whether the squad is ready only the chat moves: the player is at large, and the prompt stays.
      private function stepAside(high:Number, left:Number, hidesPrompt:Boolean) : void
      {
         var away:Number = this.mission.handsBusy ? 0 : 1;
         this.crosshair.alpha = this.playerInfo.alpha = this.quick_slots.alpha = away;
         this.contextInfo.alpha = high > 0 && hidesPrompt || this.mission.lies ? 0 : 1;
         this.chat.layoutData.alignH = high > 0 ? "left" : "center";
         this.chat.layoutData.offsetH = high > 0 ? left - this.chat.messageContainer.x : 0;
         this.chat.layoutData.offsetV = -Math.max(CHAT_FOOT,high);
         this.layout.reflow();
         if(high > 0)
         {
            this.chat.messageContainer.narrow(CHAT_BESIDE_TALK);
         }
         else
         {
            this.chat.messageContainer.widen();
         }
      }

      // The player's keys while a talk is open: the mark up or down the answers, one answer by its
      // number.
      public function mission_talk_turn(steps:int) : void
      {
         this.mission.turnMark(steps);
      }

      public function mission_talk_pick(number:uint) : void
      {
         this.mission.pickAnswer(number);
      }

      public function mission_talk_confirm() : void
      {
         this.mission.confirmAnswer();
      }

      // The player's keys while Tab shows the squad's notes: the list on or back, one row by its number.
      public function mission_note_turn(steps:int) : void
      {
         this.mission.turnNotes(steps);
      }

      public function mission_note_pick(number:uint) : void
      {
         this.mission.pickNote(number);
      }

      // The player has fired while a note he found is open.
      public function mission_shot() : void
      {
         this.mission.closeNote();
      }

      // The squad's fallen, as the game tells them in a mission (each on a change): the player himself lies with
      // `ms` left of the `whole` that a fallen player has, -1 he does not.
      public function mission_down(ms:int, whole:int) : void
      {
         this.mission.down(ms,whole);
      }

      // Whom he could help up, -1 nobody; `medkit`: 0 neither has one, 1 the fallen player's would be taken, 2 his own.
      public function mission_help(place:int, medkit:int) : void
      {
         this.mission.help(place,medkit);
      }

      // The other one's place and how much of the help is done, 0 to 1; -1 and 0 once it breaks off or ends.
      public function mission_helping(place:int, part:Number) : void
      {
         this.mission.helping(place,part);
      }

      // How much of the hold that gives up is done, 0 to 1.
      public function mission_giving_up(part:Number) : void
      {
         this.mission.givingUp(part);
      }

      // A mate at `place` lies with `ms` left, -1 he is up, dead or gone.
      public function mission_mate(place:int, ms:int) : void
      {
         this.mission.mate(place,ms);
      }

      // The call key, as the game tells it: pressed with the player's hold time (ms), or let go (0).
      public function mission_call(ms:int) : void
      {
         this.mission.holdCall(ms);
      }

      // The use key in a mission, pressed or let go: it takes a talk's marked answer, or works at what the
      // mission's prompt names.
      public function mission_use(held:Boolean) : void
      {
         if(held)
         {
            this.mission.pressUse();
         }
         else
         {
            this.mission.releaseUse();
         }
      }

      // An action key pressed during a cutscene wakes the auto-hidden skip hint.
      public function mission_scene_key() : void
      {
         this.mission.wakeSkip();
      }

      public function show_crosshair(bool:Boolean) : void
      {
         if(this.crosshair)
         {
            this.crosshair.setCrosshairVisible(bool);
         }
         stage.invalidate();
      }
      
      public function show_ammo(bool:Boolean) : void
      {
         if(bool)
         {
            if(this.ammoInd)
            {
               this.ammoInd.visible = true;
            }
         }
         else if(this.ammoInd)
         {
            this.ammoInd.visible = false;
         }
      }
      
      public function show_slots(bool:Boolean) : void
      {
         trace("showSlots::",bool,this.quick_slots.slots_list.width,this.quick_slots.slots_list.visible);
         if(bool)
         {
            if(this.quick_slots)
            {
               this.quick_slots.visible = true;
            }
         }
         else if(this.quick_slots)
         {
            this.quick_slots.visible = false;
         }
      }
      
      public function set_weapon_fire_queue_size(size:uint) : void
      {
         this.ammoInd.setQueueSize(size);
      }
      
      public function set_weapon_ammo_size(size:uint) : void
      {
         trace("H:set_weapon_ammo_size",size);
         this.ammoInd.setAmmoClip(size);
      }
      
      public function set_weapon_ammo_type(ammo_type:uint) : void
      {
         trace("H:set_weapon_ammo_type",ammo_type);
         this.ammoInd.setActiveAmmo(ammo_type);
      }
      
      public function set_ammo(value:Array) : void
      {
         trace("H:set_ammo");
         this.ammoInd.setAmmo(value);
      }
      
      public function set_body_part_hp(part:uint, value:Number, break_point:Number) : void
      {
         this.damageInd.partHP(part,value,break_point);
      }
      
      public function crit_player_body_part(part:uint, value:uint = BodyPartState.BROKEN) : void
      {
         this.damageInd.crit(part,value);
      }
      
      public function set_body_part_state(part:uint, value:uint = BodyPartState.BROKEN) : void
      {
         this.damageInd.crit(part,value);
      }
      
      public function heal_player_body_part(part:uint) : void
      {
         this.damageInd.heal(part);
      }
      
      public function reset_damage_indicator() : void
      {
         removeChild(this.damageInd);
         this.damageInd.stop();
         this.damageInd.reset();
         damageInd = new SrvDamageIndicator();
         this.damageInd.setHitmarkContainer(this.hitmarkContainer);
         this.damageInd.setCriticalIndicator(this.critInd);
         addChildAt(this.damageInd,getChildIndex(this.hud_overlay));
         this.damageInd.scaleX = this.stageWidth / 1280;
         this.damageInd.scaleY = this.stageHeight / 720;
         this.damageInd.setHP(100);
      }
      
      public function reset() : void
      {
         trace("HUD::reset");
         this._artefactOfferKey = "";
         this._artefactOfferValue = "";
         this._nativeContext = {text:"",value:0,visible:true};
         this._modeNotice.reset();
         this.followModeNotice();
         this._pregameText = "";
         this._roomHistory.reset();
         this.followRoomHistory();
         this.mission.reset();
         this.mission_scene(0,0);
         // a new match starts with the interface shown (the movie is the last match's; the exe's
         // patch 62 shows the player icons' with it); a forced one stays forced until patch 65
         // tells the movie the new match's state
         this.hide_interface(false);
         this.clear_minimap();
         this.chat.clear();
         this.voiceSpeakers.clear();
         this.show_ammo(false);
         this.show_slots(false);
         this.show_game_info(false);
         this.show_crosshair(false);
         this.show_player_list(false);
         // the kits too: the exe's patch 113 puts its own kits state away at the same start, so
         // the match's first showing of them tells the movie its kit
         this.show_profiles_selector(false);
         this.show_oxygen(false);
         this.show_stamina(false);
         this.combatLog.clear();
         this.crosshair.setDamage(0,0,false,false);
         this.damageInd.reset();
         this.damageInd.setHitmarkContainer(this.hitmarkContainer as Sprite);
         this.quick_slots.clean();
         this.srp_hold_charge(HoldCharge.CROSSHAIR,0);
         this.contextInfo.visible = true;
         this.contextInfo2.visible = false;
         this.connectionInfo.visible = false;
         this.show_pregame(false);
         this.set_match_time("");
         this.deathEyes.countdown("");
         this.deathEyes.black = false;
         this.endArtefactHunt();
         this.showFrozen(MarkedPlaces.NONE);
         this.showRevealed(RevealedPlaces.NONE);
         this.resetRevealNotice();
         if(this.progress_indicator.respawn_time)
         {
            this.set_respawn_time("");
         }
      }
      
      // Voice chat (exe patch 66, docs/notes/voice-chat.md): those talking now, each its name and
      // side, "mate" or "opponent" (none: nobody). Called on a change only.
      public function srp_voice_talking(... speakers) : void
      {
         this.voiceSpeakers.update(speakers);
      }

      // The exe's answers to the Tab list's player menu's voice entries (exe patch 66): whether a
      // place's voice can be muted and is, and a voice mute done or not.
      public function srp_voice_menu(place:uint, offered:uint, muted:uint) : void
      {
         this._rowMenu.voiceOffered(place,offered != 0,muted != 0);
      }

      public function srp_voice_mute(place:uint, done:uint) : void
      {
         this._rowMenu.voiceMuted(place,done != 0);
      }

      public function clear_minimap() : void
      {
         this.minimap.clear_minimap();
         this.tabMinimap.clear_minimap();
      }
      
      public function set_minimap_props(value:Object) : void
      {
         this.minimap.setProps(value);
         this.tabMinimap.setProps(value);
         this.updateFullMinimapLayout();
      }
      
      private function updateFullMinimapLayout() : void
      {
         trace("updateMinimapLayout");
         var ST_X:uint = 440;
         var ST_Y:uint = 245;
         var AREA:uint = 460;
         var rect:Rectangle = this.tabMinimap.getVisibleRectangle();
         var mapSizeX:int = rect.width;
         var mapSizeY:int = rect.height;
         this.tabMinimap.x = ST_X - rect.x + (AREA - mapSizeX) / 2;
         this.tabMinimap.y = ST_Y - rect.y + (AREA - mapSizeY) / 2;
      }
      
      public function update_objects(objects_array:Array) : void
      {
         this.minimap.setObjectData(objects_array);
         this.tabMinimap.setObjectData(objects_array);
      }
      
      public function update_players(players_array:Array) : void
      {
         this.minimap.setPlayersData(players_array);
         this.tabMinimap.setPlayersData(players_array);
         this.mission.players(players_array);
      }
      
      public function update_local_player(position_x:Number, position_y:Number, rotation:Number, team:uint) : void
      {
         trace("update_local_player",position_x,position_y,rotation,team);
         this.minimap.updatePlayerPos(position_x,position_y,rotation,team);
         this.tabMinimap.updatePlayerPos(position_x,position_y,rotation,team);
         this.mission.face(position_x,position_y,rotation);
         if(this._last_rotation - rotation > 0.0001 || this._last_rotation - rotation < -0.0001)
         {
            _last_rotation = rotation;
            this.damageInd.updateHitmarks(rotation);
         }
      }
      
      public function set_rotable(rotable:Boolean) : void
      {
         this.minimap.setRotable(rotable);
      }
      
      // The Tab list is part of a mission's page (MissionTab), or a match's own.
      private function giveTabList(toMission:Boolean) : void
      {
         if(toMission != this.mission.tab.hasList)
         {
            this.mission.tab.hasList = toMission;
            if(!toMission)
            {
               this._bodies = {};
            }
            this.layout.reflow();
            this.mission.place(this.stageWidth,this.stageHeight);
         }
      }

      public function set_game_type(type:uint) : void
      {
         if((this.topRow() != null || this._gameType == this.GAME_MODE_ARMS_RACE) && this.progress_indicator.layoutData)
         {
            this.progress_indicator.layoutData.alignH = "center";
         }
         if(this._researchCountdowns != null)
         {
            this._researchCountdowns.restore();
            this._researchCountdowns = null;
         }
         _gameType = type;
         this.drawGameInfo();
         this._freezeContext = null;
         this._freezeWasFrozen = false;
         this.roundFade.show(0);
         if(type != 12)
         {
            this.showFrozen(MarkedPlaces.NONE);
            this.showRevealed(RevealedPlaces.NONE);
            this.resetRevealNotice();
         }
         // The game type's notice: another type's ends first (ModeNotice.begin waits for none).
         var notice:String = ModeIntroText.ofGameType(type);
         for each(var other:String in ModeIntroText.gameTypeNotices())
         {
            if(other != notice)
               this._modeNotice.cancel(other);
         }
         if(notice != null)
            this._modeNotice.begin(notice);
         this.refresh_context();
         this.researchUnits.visible = type == this.GAME_MODE_RESEARCH;
         this.researchUnits.removeEventListener(Event.ENTER_FRAME,this.onResearchFrame);
         if(type != this.GAME_MODE_ARTEFACT_HUNT)
         {
            this.endArtefactHunt();
         }
         if(type != this.GAME_MODE_CATCH_BATTERY)
         {
            this.endCatchBattery();
         }
         if(type != this.GAME_MODE_ARMS_RACE)
         {
            this.endArmsRace();
         }
         var solo:Boolean = type == this.GAME_MODE_FREE_FOR_ALL || type == this.GAME_MODE_CATCH_BATTERY
            || type == this.GAME_MODE_ARMS_RACE;
         this.player_list.players.ranked = solo;
         this.giveTabList(type == this.GAME_MODE_MISSION);
         // a free for all has no team: its chat has no team tab (GameChat.teamChannel)
         this.chat.teamChannel = !solo;
         this._ffaProgress.hide();
         if(type == this.GAME_MODE_CATCH_BATTERY)
         {
            this.progress_indicator.gotoAndStop(this.GAME_MODE_TEAMDEATHMATCH + 1);
            this._ffaProgress.show(this.progress_indicator);
            this.minimap.catchBattery = this.tabMinimap.catchBattery = true;
            this.followTopRow();
            this.drawCatchBattery();
            return;
         }
         if(type == this.GAME_MODE_FREE_FOR_ALL || type == this.GAME_MODE_ARMS_RACE)
         {
            // Reuse the timer's frame, hiding every team counter.
            this.progress_indicator.gotoAndStop(this.GAME_MODE_TEAMDEATHMATCH + 1);
            this._ffaProgress.show(this.progress_indicator);
            if(type == this.GAME_MODE_ARMS_RACE)
            {
               this.followTopRow();
               this.followIndicator();
            }
            return;
         }
         if(type == 12)
         {
            this.progress_indicator.gotoAndStop(this.GAME_MODE_TEAMDEATHMATCH + 1);
            this.set_game_progress(0,0);
            return;
         }
         if(type == this.GAME_MODE_MISSION)
         {
            // the frame with the label that takes the match's time (matchTime)
            this.progress_indicator.gotoAndStop(this.GAME_MODE_TEAMDEATHMATCH + 1);
            return;
         }
         if(this.topRow() != null)
         {
            this.followTopRow();
            this.progress_indicator.gotoAndStop(this.GAME_MODE_TEAMDEATHMATCH + 1);
            if(this.progress_indicator.team1LastPlayers)
            {
               this.progress_indicator.team1LastPlayers.visible = false;
               this.progress_indicator.team2LastPlayers.visible = false;
            }
            this.drawArtefactHunt();
            return;
         }
         this.progress_indicator.gotoAndStop(this._gameType + 1);
      }

      // Freeze Tag uses the stock team score bars (full at the wins a match takes) and collection/thaw widget.
      public function freeze_tag_score(own:uint, other:uint, wins:uint) : void
      {
         if(this._gameType != 12) this.set_game_type(12);
         this.progress_indicator.team_1_score.maximum = wins;
         this.progress_indicator.team_2_score.maximum = wins;
         this.set_game_progress(own,other);
      }

      // Status: 0 playing; 1/2/3 match win/loss/draw; 4/5/6 round win/loss/draw (its 3 s); 7 the
      // round's fade, 8 its countdown (Artifact Hunt's restart, its phase ids): remaining ms of
      // whole. thaw: the thaw time in ms (THAW_MS); the bar shows progress of it. thawsIn: the
      // frozen player's time left to the auto-thaw (ms).
      public function freeze_tag_update(frozen:uint, progress:uint, status:uint, remaining:uint, thaw:uint, thawsIn:uint, whole:uint = 0) : void
      {
         this.roundFade.show(RoundFade.blackOf(status,Math.max(0,whole - remaining),whole));
         // The last freeze also ends a round; it still gets the freeze cue.
         var isFrozen:Boolean = frozen != 0;
         if(isFrozen && !this._freezeWasFrozen)
            ExternalInterface.call("sound_play",UiSound.DAMAGE_NOT_PIERCED);
         this._freezeWasFrozen = isFrozen;
         this.showFreezeResult(status,remaining);
         var text:String;
         if(status >= 1 && status <= 6)
         {
            // The round's and the match's result: a notice (showFreezeResult), not this line.
            this._freezeContext = null;
            this.refresh_context();
            return;
         }
         else if(status == ArtefactHuntState.COUNTDOWN)
            text = LocalizationData.getName("st_final_countdown") + " " + ArtefactHuntLook.clock(remaining);
         else if(isFrozen)
            text = LocalizationData.format("st_srp_hud_freeze_frozen", freezeClock(thawsIn));
         else
            text = LocalizationData.getName(progress > 0 ? "st_srp_hud_freeze_thawing" : "st_srp_hud_freeze_help");
         // Let native pickup/use prompts own the widget during ordinary play.
         this._freezeContext = status != ArtefactHuntState.FADE && (isFrozen || progress > 0 || status != 0)
            ? {text:text,value:status == 0 ? Math.floor(progress * 100 / thaw) : 0,visible:true} : null;
         this.refresh_context();
      }

      // The round's result (status 4 to 6, its seconds to the next round) and the match's (1 to 3):
      // Freeze Tag's notice, where the game's own are (the battery's, a stock match's end), held while
      // the status lasts, its seconds following; then its fade.
      private function showFreezeResult(status:uint, remaining:uint) : void
      {
         var text:String = null;
         if(status >= 1 && status <= 3)
            text = LocalizationData.getName(status == 1 ? "st_srp_hud_freeze_win" : status == 2 ? "st_srp_hud_freeze_lose" : "st_srp_hud_freeze_draw");
         else if(status >= 4 && status <= 6)
            text = LocalizationData.format(status == 4 ? "st_srp_hud_freeze_round_win" : status == 5 ? "st_srp_hud_freeze_round_lose" : "st_srp_hud_freeze_round_draw", String(Math.ceil(remaining / 1000)));
         if(text != null && text != this._freezeNotice.text)
            this.showShortMessage(this._freezeNotice,text,NOTICE_SIZE,Number.POSITIVE_INFINITY);
         else if(text == null && this._freezeResult != null && this._freezeNotice.text == this._freezeResult)
            this._freezeNotice.fadeOut(getTimer());
         this._freezeResult = text;
      }

      // m:ss of a time in ms, rounded up.
      private static function freezeClock(ms:uint) : String
      {
         var seconds:uint = Math.ceil(ms / 1000);
         var rest:uint = seconds % 60;
         return String(Math.floor(seconds / 60)) + ":" + (rest < 10 ? "0" : "") + String(rest);
      }

      // The frozen places (bit n: place n), sent each frame (exe patch 160, freeze_tag::on_hud): their
      // Tab rows' names, and their dots on the minimap and the Tab map while they are teammates, ice blue.
      public function freeze_tag_rows(mask:uint) : void
      {
         if(mask != this._frozen.mask)
         {
            this.showFrozen(new FrozenPlaces(mask));
         }
      }

      private function showFrozen(places:MarkedPlaces) : void
      {
         this._frozen = places;
         this.markPlaces(places);
      }

      // Their colour on the Tab rows' names and on both maps.
      private function markPlaces(places:MarkedPlaces) : void
      {
         this.player_list.players.marked = places;
         this.minimap.marked = places;
         this.tabMinimap.marked = places;
      }

      // The revealed places (bit n: place n): a team's last one fighting, his teammates frozen, two at
      // least (FreezeTag::last_standing), sent each frame (exe patch 160, freeze_tag::on_hud). The exe
      // lists him among the enemies of the other team's maps; the Tab map marks his dot red, which an
      // enemy's icon alone never draws (RevealedMark): the owner, 2026-11-26, "only the UI map when
      // tabbing doesn't have a red mark". The corner minimap too, by REVEALED_ON_MINIMAP.
      public function freeze_tag_revealed(mask:uint) : void
      {
         if(mask != this._revealed.mask)
         {
            this.showRevealed(new RevealedPlaces(mask));
         }
      }

      // The corner minimap marks him too while this is true (the owner, 2026-11-26: "minimap can show
      // too"; first "no"): the one switch, false for the Tab map alone. Within its circle: a dot beyond
      // it is clipped there, as every dot.
      public static const REVEALED_ON_MINIMAP:Boolean = true;

      // A last one fighting's reveal, sent each frame (exe patch 160, freeze_tag::on_hud;
      // RevealNotice): each side's whose (0 none, 1 the viewer, 2 his last teammate, 3 the enemy's
      // last one) and the ms left (0: revealed). A side that starts counting, or is revealed, gives
      // one popup, Freeze Tag's notice, REVEAL_POPUP_MS fully shown between its fades; no countdown.
      public static const REVEAL_POPUP_MS:uint = 4000;

      public function freeze_tag_reveal(own:uint, ownLeft:uint, enemy:uint, enemyLeft:uint) : void
      {
         this._revealNotice.tell(own,ownLeft,enemy,enemyLeft);
         // A popup told while one is shown (a thaw, then down to one again) refreshes it.
         if(this._revealNotice.text != null)
         {
            this.showShortMessage(this._freezeNotice,this._revealNotice.text,NOTICE_SIZE,REVEAL_POPUP_MS);
         }
      }

      // A new match or another mode: no side counted; a notice still shown goes.
      private function resetRevealNotice() : void
      {
         this._revealNotice.reset();
         this._freezeNotice.hide();
         this._freezeResult = null;
      }

      // Freeze Tag's notice, for the harness (scripts/freeze-tag-hud).
      public function get freezeNotice() : ShortMessage
      {
         return this._freezeNotice;
      }

      // The game's own notices (show_parametrized_message 0x2375C0's every caller in the exe: the
      // battery's in Protective device, a team match's end, the welcomes, the Onyx hint, and the
      // exe patches' through it: Free for All's, Artifact Hunt's): its text 21h (33) large, its first
      // line 14h (20) % down the screen. Freeze Tag's notices take the same (the owner, 2026-11-27:
      // "last enemy revealed are a bit too low, the message should be high", "just like with
      // batteries"; #2673's 22 at 30 % was under the mode notice).
      public static const NOTICE_SIZE:uint = 33;
      public static const NOTICE_SHIFT:uint = 20;
      // Between the game's message and Freeze Tag's notice under it, both shown.
      private static const NOTICE_GAP:Number = 6;

      // A short message shown or refreshed from now, on top of the root's parts; then its fades and
      // its end each frame (followShortMessages).
      private function showShortMessage(message:ShortMessage, text:String, size:uint, holdMs:Number) : void
      {
         message.show(text,size,holdMs,getTimer());
         addChild(message.clip);
         this.placeShortMessages();
         this.followShortMessages();
      }

      // Each one's first line its shift down the screen, unless that is over the mode notice (shown
      // under the timer at a match's start: Blackout's battery messages, a reveal then): under it;
      // Freeze Tag's notice under the game's message while both are shown (an Onyx hint over a
      // reveal: two clips at one place). Set at each one's showing and when the mode notice reaches
      // lower (followModeNotice), so a message shown does not move up when another ends.
      private function placeShortMessages() : void
      {
         var shared:TextField = this.contextInfo3.mc_text.contextText;
         var own:TextField = this._freezeNotice.clip.mc_text.contextText;
         var sharedData:LayoutData = this.contextInfo3.layoutData;
         var ownData:LayoutData = this._freezeNotice.clip.layoutData;
         if(sharedData == null || ownData == null) return;
         sharedData.offsetV = this.stageHeight / 100 * this._messageShift - shared.textHeight / shared.numLines;
         ownData.offsetV = this.stageHeight / 100 * NOTICE_SHIFT - own.textHeight / own.numLines;
         if(this.layout) this.layout.reflow();
         this._messagesFloor = this.modeNoticeFloor();
         var sharedBounds:Rectangle = shared.getBounds(this);
         var down:Number = Math.max(0,this._messagesFloor - sharedBounds.top);
         sharedData.offsetV += down;
         var ownFloor:Number = this._messagesFloor;
         if(this._message.text != null && this._freezeNotice.text != null)
            ownFloor = Math.max(ownFloor,sharedBounds.bottom + down + NOTICE_GAP);
         ownData.offsetV += Math.max(0,ownFloor - own.getBounds(this).top);
         if(this.layout) this.layout.reflow();
      }

      // The top short messages may take: under the mode notice while it is shown.
      private function modeNoticeFloor() : Number
      {
         return this._modeNotice.visible ? this._modeNotice.label.getBounds(this).bottom + NOTICE_GAP : Number.NEGATIVE_INFINITY;
      }

      // Each frame while a short message is shown: its alpha, its end.
      private function followShortMessages(event:Event = null) : void
      {
         var now:int = getTimer();
         var shown:Boolean = this._message.draw(now);
         shown = this._freezeNotice.draw(now) || shown;
         if(shown)
            addEventListener(Event.ENTER_FRAME,this.followShortMessages);
         else
            removeEventListener(Event.ENTER_FRAME,this.followShortMessages);
      }

      private function showRevealed(places:RevealedPlaces) : void
      {
         this._revealed = places;
         this.tabMinimap.revealed = places;
         this.minimap.revealed = REVEALED_ON_MINIMAP ? places : RevealedPlaces.NONE;
      }

      public function set_ffa_progress(own:int, top:int, target:int) : void
      {
         this._ffaProgress.tell(own,top,target);
      }

      public function set_match_time_progress(time_left:uint, time_total:uint) : void
      {
         this.progress_indicator.radialTime.setTime(time_left,time_total);
      }
      
      public function set_match_time(time:String) : void
      {
         this.matchTime().text = time;
         this._modeNotice.update(getTimer(),true,this.pregameInfo.visible);
         this.followModeNotice();
      }

      // The match's time left as the mode shows it: Team Deathmatch's, Research's and free for all's
      // label (a mission's is off the screen), or the other modes' (progress_indicator's frames).
      private function matchTime() : Object
      {
         if(this._gameType == this.GAME_MODE_TEAMDEATHMATCH || this._gameType == this.GAME_MODE_RESEARCH
            || this._gameType == this.GAME_MODE_FREE_FOR_ALL || this._gameType == 12 || this._gameType == this.GAME_MODE_ARTEFACT_HUNT
            || this._gameType == this.GAME_MODE_CATCH_BATTERY || this._gameType == this.GAME_MODE_ARMS_RACE
            || this._gameType == this.GAME_MODE_MISSION)
         {
            return this.progress_indicator.match_time_2_tdm;
         }
         return this.progress_indicator.match_time_2;
      }
      
      public function show_context(bool:Boolean) : void
      {
         this._nativeContext.visible = bool;
         this.refresh_context();
      }
      
      public function show_context_message(bool:Boolean) : void
      {
         this.contextInfo2.visible = bool;
      }
      
      // The game's short message (show_parametrized_message 0x2375C0, and the exe patches' through
      // it): `time` ms fully shown between its fades (0: until the next), `fonSize` its text's size,
      // its first line `shift` % down the screen. Told again while shown, it is refreshed.
      public function set_parameterized_message(text:String, fonSize:uint, shift:uint, time:uint = 2500) : void
      {
         // %s in a message is its time on screen, in seconds (Onyx's activation hint: its active's time, exe patch 54).
         text = text.split("%s").join(String(Math.ceil(time / 1000)));
         this._messageShift = shift;
         this.showShortMessage(this._message,text,fonSize,time != 0 ? time : Number.POSITIVE_INFINITY);
      }

      public function hideParameterized() : void
      {
         this._message.fadeOut(getTimer());
      }

      public function set_warning_message(text:String, time:int = 2500) : void
      {
         if(!this.connectionInfo.visible)
         {
            this.connectionInfo.visible = true;
         }
         addChild(this.connectionInfo);
         if(this.connectionInfo.currentFrame == this.connectionInfo.totalFrames)
         {
            this.connectionInfo.gotoAndPlay(0);
         }
         if(this.connectionInfo.mc_text.mc_text_w.contextText.text != text)
         {
            this.connectionInfo.gotoAndPlay(0);
            this.connectionInfo.mc_text.mc_text_w.setText(text);
         }
         if(this._warningTimeout)
         {
            clearTimeout(this._warningTimeout);
         }
         _warningTimeout = setTimeout(this.hideWarning,time);
      }
      
      public function hideWarning() : void
      {
         this.connectionInfo.gotoAndPlay("hide");
      }
      
      public function set_context_message(text:String, value:int = -1) : void
      {
         if(!this.contextInfo2.visible)
         {
            this.contextInfo2.visible = true;
         }
         addChild(this.contextInfo2);
         if(this.contextInfo2.currentFrame == this.contextInfo2.totalFrames)
         {
            this.contextInfo2.gotoAndPlay(0);
         }
         if(this.contextInfo2.mc_text.contextText.text != text)
         {
            this.contextInfo2.gotoAndPlay(0);
            this.contextInfo2.mc_text.contextText.text = text;
         }
         if(this._contextTimeout)
         {
            clearTimeout(this._contextTimeout);
         }
         _contextTimeout = setTimeout(this.hideContext,5000);
      }
      
      public function hideContext() : void
      {
         this.contextInfo2.gotoAndPlay(15);
      }
      
      public function add_points(text:String, value:int) : void
      {
         this.show_context(true);
         this._pointsTimer.reset();
         this._pointsTimer.start();
         var textField:TextField = this.contextInfo.textPoints;
         textField.border = true;
         textField.selectable = true;
         trace("points_added",text,textField.numLines,"/",textField.text == "","/");
         textField.appendText((textField.text == "" ? "" : "\n") + text + (value > 0 ? "+" : "") + String(value));
         trace("origin",textField.text,textField.numLines);
         if(textField.numLines > 4)
         {
            textField.text = textField.text.slice(textField.getLineOffset(2));
         }
         trace("add_points_2",textField.numLines);
      }
      
      protected function removePoints(e:Event = null) : void
      {
         var textField:TextField = this.contextInfo.textPoints;
         var originText:String = textField.text;
         var start:int;
         trace("removePoints",textField.numLines,"|");
         if(textField.numLines > 1)
         {
            start = textField.getLineLength(1);
            originText = originText.slice(start);
         }
         else
         {
            originText = "";
            this._pointsTimer.reset();
            this._pointsTimer.stop();
         }
         textField.text = originText;
         trace("removePoints_01::\n",start,textField.numLines,originText);
      }
      
      public function set_context(text:String, value:int = 0, time:int = 1000) : void
      {
         this._nativeContext = {text:text,value:value,visible:true};
         if(this._contextTimeout2) clearTimeout(this._contextTimeout2);
         this.refresh_context();
      }
      
      public function hide_context() : void
      {
         this.show_context(false);
      }
      
      public function set_tickets_required(value:uint) : void
      {
         if(this._gameType == this.GAME_MODE_TEAMDEATHMATCH || this._gameType == this.GAME_MODE_RESEARCH)
         {
            this.progress_indicator.team_1_score.maximum = value;
            this.progress_indicator.team_2_score.maximum = value;
         }
      }
      
      public function set_artifacts_required(value:uint) : void
      {
         _artifacts = value;
         this.set_artifacts_progress(Team.FIRST,0);
         this.set_artifacts_progress(Team.SECOND,0);
         if(this.progress_indicator.layoutData)
         {
            this.progress_indicator.layoutData.offsetH = Math.ceil(this.progress_indicator.width / 2);
         }
         if(this.layout)
         {
            this.layout.reflow();
         }
      }
      
      public function setTeams(value1:String, value2:String) : void
      {
         this.progress_indicator.team_1.text = value1;
         this.progress_indicator.team_2.text = value2;
      }
      
      public function set_last_players(team1Players:uint, team1TotalPlayers:uint, team2Players:uint, team2TotalPlayers:uint) : void
      {
         trace("set_last_players::",team1Players,team1TotalPlayers,team2Players,team2TotalPlayers,"GM::",this._gameType);
         if(this._gameType == this.GAME_MODE_TEAMDEATHMATCH)
         {
            this.progress_indicator.team1LastPlayers.rendererStep = 20;
            this.progress_indicator.team1LastPlayers.maximum = team1TotalPlayers;
            this.progress_indicator.team1LastPlayers.value = team1Players;
            this.progress_indicator.team2LastPlayers.rendererStep = 20;
            this.progress_indicator.team2LastPlayers.maximum = team2TotalPlayers;
            this.progress_indicator.team2LastPlayers.value = team2Players;
         }
      }
      
      public function set_game_progress(team1:uint, team2:uint) : void
      {
         trace("set_game_progress::",team1,team2);
         // the game tells it in every mode; a mission has no points
         if(this._gameType == this.GAME_MODE_MISSION)
         {
            return;
         }
         if((this._gameType == this.GAME_MODE_RESEARCH || this._gameType == 12) && this.progress_indicator.team_1_score)
         {
            this.progress_indicator.team1Progress.visible = this.progress_indicator.team_1_score.visible = true;
            this.progress_indicator.team2Progress.visible = this.progress_indicator.team_2_score.visible = true;
            this.progress_indicator.team1LastPlayers.visible = false;
            this.progress_indicator.team2LastPlayers.visible = false;
            this.progress_indicator.team_1_score.value = team1;
            this.progress_indicator.team_2_score.value = team2;
            this.progress_indicator.team1Progress.text = String(team1);
            this.progress_indicator.team2Progress.text = String(team2);
         }
         else if(this._gameType == this.GAME_MODE_TEAMDEATHMATCH)
         {
            this.progress_indicator.team1Progress.visible = this.progress_indicator.team_1_score.visible = team1 > 0;
            this.progress_indicator.team2Progress.visible = this.progress_indicator.team_2_score.visible = team2 > 0;
            this.progress_indicator.team1LastPlayers.visible = team1 == 0;
            this.progress_indicator.team2LastPlayers.visible = team2 == 0;
            this.progress_indicator.team_1_score.value = team1;
            this.progress_indicator.team_2_score.value = team2;
            this.progress_indicator.team1Progress.text = String(team1);
            this.progress_indicator.team2Progress.text = String(team2);
         }
         else if(this._gameType == this.GAME_MODE_FREE_FOR_ALL || this._gameType == this.GAME_MODE_CATCH_BATTERY
            || this._gameType == this.GAME_MODE_ARMS_RACE)
         {
            // Native progress refreshes must keep the team counters hidden.
            this._ffaProgress.draw();
         }
         else if(this._gameType == this.GAME_MODE_ARTEFACT_HUNT)
         {
            // the update's (own team first, sudden death's last players)
            this.drawHuntBars();
         }
         else
         {
            this.set_artifacts_progress(Team.FIRST,team1);
            this.set_artifacts_progress(Team.SECOND,team2);
         }
         if(this.progress_indicator.layoutData)
         {
            this.progress_indicator.layoutData.offsetH = Math.ceil(this.progress_indicator.width / 2);
         }
         if(this.layout)
         {
            this.layout.reflow();
         }
      }
      
      // Research (mode 5), every frame the state changes and every second
      // (research_arena::research_update_hud): the game's own team, the teams'
      // points, the points to win, the number of units, then nine numbers a
      // unit: cp_id, x, -z (the minimap's pos_x, pos_y), owner, the team
      // taking it, its capture 0..100, the players of team 0 and 1 inside,
      // whether the game's own player is inside. A team is 0, 1 or 2 (none).
      public function research_update(... values) : void
      {
         var ownTeam:uint = uint(values[0]);
         var goal:uint = uint(values[3]);
         var count:uint = uint(values[4]);
         var units:Array = [];
         var i:uint = 0;
         var at:uint;
         while(i < count && 5 + 9 * i + 8 < values.length)
         {
            at = 5 + 9 * i;
            units.push({
               "cp_id":uint(values[at]),
               "pos_x":Number(values[at + 1]),
               "pos_y":Number(values[at + 2]),
               "owner":uint(values[at + 3]),
               "capturing":uint(values[at + 4]),
               "progress":Number(values[at + 5]),
               "inside_0":uint(values[at + 6]),
               "inside_1":uint(values[at + 7]),
               "local":uint(values[at + 8]) != 0,
               "left":5 + 9 * count + i < values.length ? Number(values[5 + 9 * count + i]) : 0
            });
            i++;
         }
         if(this._gameType != this.GAME_MODE_RESEARCH)
         {
            this.set_game_type(this.GAME_MODE_RESEARCH);
         }
         if(this.progress_indicator.team_1_score && this.progress_indicator.team_1_score.maximum != goal)
         {
            this.progress_indicator.team_1_score.maximum = goal;
            this.progress_indicator.team_2_score.maximum = goal;
         }
         this.researchUnits.update(units,ownTeam);
         this.placeTopRow();
         this.minimap.setResearchUnits(units,ownTeam);
         this.tabMinimap.setResearchUnits(units,ownTeam);
      }
      
      // Artifact Hunt (mode 13), at a change and every 60 frames (the exe patch's artefact_hunt
      // module; docs/notes/artefact_hunt.md "HUD calls"): 30 numbers, the whole state
      // (ArtefactHuntState). A call outside the contract's domains is refused and changes nothing.
      public function artefact_hunt_update(... values) : void
      {
         var state:ArtefactHuntState = ArtefactHuntState.parse(values,getTimer());
         if(state == null)
         {
            return;
         }
         if(this._gameType != this.GAME_MODE_ARTEFACT_HUNT)
         {
            this.set_game_type(this.GAME_MODE_ARTEFACT_HUNT);
         }
         this._hunt = state;
         this.drawArtefactHunt();
      }

      // Catch the Artifact (mode 19), told by the exe patch at a change, every 60 frames and after
      // hud.initialize_match: own, top, target (held seconds), a return's whole time, the lying
      // artefacts' count, their places and returns, the carriers' places (CatchBatteryState). A call
      // outside the contract's domains is refused and changes nothing.
      public function catch_battery_update(... values) : void
      {
         var state:CatchBatteryState = CatchBatteryState.parse(values,getTimer());
         if(state == null)
         {
            return;
         }
         if(this._gameType != this.GAME_MODE_CATCH_BATTERY)
         {
            this.set_game_type(this.GAME_MODE_CATCH_BATTERY);
         }
         this._catch = state;
         this.drawCatchBattery();
      }

      // Catch the Battery: each roster place's held seconds (s0..s19), for the Tab list's ranking and
      // its rows.
      public function catch_battery_held(... values) : void
      {
         var held:Array = [];
         for(var i:int = 0; i < values.length; i++)
         {
            var seconds:Number = Number(values[i]);
            if(!isFinite(seconds) || seconds < 0 || seconds > CatchBatteryState.MOST_SECONDS)
            {
               trace("catch_battery_held refused: place " + i + " (" + values + ")");
               return;
            }
            held.push(int(seconds));
         }
         this.player_list.players.held = held;
      }

      // Arms Race (mode 20), told by the exe patch at a change and after hud.initialize_match: each roster
      // place's kills that count for the ladder (k0..k19), 0 to 31 (two a gun, the battery's strike the
      // 31st), for the Tab list's ranking and its score column (the owner, 2026-12-03: "enough to just
      // show number of kills"). A call outside the domain is refused and changes nothing.
      public function arms_race_kills(... values) : void
      {
         if(this._gameType != this.GAME_MODE_ARMS_RACE)
         {
            this.set_game_type(this.GAME_MODE_ARMS_RACE);
         }
         var kills:Array = [];
         for(var i:int = 0; i < values.length; i++)
         {
            var count:Number = Number(values[i]);
            if(!isFinite(count) || count < 0 || count > LADDER_KILLS || count != int(count))
            {
               trace("arms_race_kills refused: place " + i + " (" + values + ")");
               return;
            }
            kills.push(int(count));
         }
         this.player_list.players.ladder = kills;
      }

      // The kills that win Arms Race: two with each of 15 guns, one with the battery.
      protected const LADDER_KILLS:int = 31;

      // The mode's ranking forgotten (another mode, a new match).
      private function endArmsRace() : void
      {
         if(this.player_list.players.ladder != null)
         {
            this.player_list.players.ladder = null;
         }
      }

      // The lying artefacts from _catch: their returns under the timer, their places on the minimaps;
      // the carriers' dots marked there.
      private function drawCatchBattery() : void
      {
         if(this._gameType != this.GAME_MODE_CATCH_BATTERY)
         {
            return;
         }
         var state:CatchBatteryState = this._catch;
         var batteries:Array = state == null ? [] : state.batteries;
         var carriers:Array = state == null ? [] : state.carriers;
         if(state == null)
         {
            this.catchRow.clear();
         }
         else
         {
            this.catchRow.draw(state,getTimer());
         }
         this.minimap.setCatchBattery(batteries,carriers);
         this.tabMinimap.setCatchBattery(batteries,carriers);
         this.placeTopRow();
      }

      // The mode's state forgotten and nothing of it shown (another mode, a new match).
      private function endCatchBattery() : void
      {
         if(this._catch == null && !this.minimap.catchBattery)
         {
            return;
         }
         this._catch = null;
         this.catchRow.clear();
         this.player_list.players.held = null;
         this.minimap.catchBattery = this.tabMinimap.catchBattery = false;
         this.minimap.setCatchBattery([],[]);
         this.tabMinimap.setCatchBattery([],[]);
      }

      // Everything of the mode from _hunt; nothing without one.
      private function drawArtefactHunt() : void
      {
         var state:ArtefactHuntState = this._hunt;
         if(state == null || this._gameType != this.GAME_MODE_ARTEFACT_HUNT)
         {
            return;
         }
         this.drawHuntBars();
         this.spreadHuntBars(state.waveComing ? this.huntRow.wave.room : 0);
         this.huntRow.draw(state,getTimer());
         this.roundFade.update(state,getTimer());
         this.minimap.setArtefactHunt(state);
         this.tabMinimap.setArtefactHunt(state);
         this.placeTopRow();
      }

      // The mode's state forgotten and nothing of it shown (another mode, a new match).
      private function endArtefactHunt() : void
      {
         if(this._hunt == null)
         {
            return;
         }
         this._hunt = null;
         this.spreadHuntBars(0);
         this.huntRow.clear();
         this.roundFade.update(null,0);
         this.minimap.setArtefactHunt(null);
         this.tabMinimap.setArtefactHunt(null);
      }

      // The teams' points in Team Deathmatch's bars, the own team's first (blue); in sudden death,
      // as Team Deathmatch's last tickets, the players still in (its heads) in their place.
      private function drawHuntBars() : void
      {
         var bar:SrvMatchProgress = this.progress_indicator;
         var state:ArtefactHuntState = this._hunt;
         if(state == null || !bar.team_1_score)
         {
            return;
         }
         var sudden:Boolean = state.suddenDeath;
         bar.team_1_score.maximum = bar.team_2_score.maximum = state.goal;
         bar.team1Progress.visible = bar.team_1_score.visible = !sudden;
         bar.team2Progress.visible = bar.team_2_score.visible = !sudden;
         bar.team1LastPlayers.visible = bar.team2LastPlayers.visible = sudden;
         bar.team_1_score.value = state.ownScore;
         bar.team_2_score.value = state.enemyScore;
         bar.team1Progress.text = String(state.ownScore);
         bar.team2Progress.text = String(state.enemyScore);
         if(sudden)
         {
            bar.team1LastPlayers.rendererStep = bar.team2LastPlayers.rendererStep = 20;
            bar.team1LastPlayers.maximum = state.ownTotal;
            bar.team1LastPlayers.value = state.ownAlive;
            bar.team2LastPlayers.maximum = state.enemyTotal;
            bar.team2LastPlayers.value = state.enemyAlive;
         }
      }

      // The indicator's parts as the timeline placed them, before spreadHuntBars moved them.
      private var _huntBarsAt:Array = null;

      // Room after the match time for the wave (in the row's units, 0 none): each team's bar and its
      // texts move apart by half of it, the time to the left by half, so that it and the wave stay
      // centred between them.
      private function spreadHuntBars(room:Number) : void
      {
         var bar:SrvMatchProgress = this.progress_indicator;
         if(bar == null || bar.match_time_2_tdm == null || bar.team_1_score == null)
         {
            return;
         }
         var parts:Array = [[bar.team_1_score,-1],[bar.team1Progress,-1],[bar.team1LastPlayers,-1],
            [bar.team_2_score,1],[bar.team2Progress,1],[bar.team2LastPlayers,1],[bar.match_time_2_tdm,0]];
         if(this._huntBarsAt == null)
         {
            if(room == 0)
            {
               return;
            }
            this._huntBarsAt = [];
            for each(var p:Array in parts)
            {
               this._huntBarsAt.push(p[0] == null ? 0 : p[0].x);
            }
         }
         // the row's units in the indicator's
         var k:Number = this.huntRow.transform.concatenatedMatrix.a / bar.transform.concatenatedMatrix.a;
         var half:Number = room * k / 2;
         for(var i:int = 0; i < parts.length; i++)
         {
            var part:* = parts[i][0];
            if(part != null)
            {
               // the time to the left, each bar outwards
               part.x = this._huntBarsAt[i] + (parts[i][1] == 0 ? -half : parts[i][1] * half);
            }
         }
         if(room == 0)
         {
            this._huntBarsAt = null;
         }
      }

      // The mode's row under the bars: Research's units, Artifact Hunt's artefact, Catch the Battery's
      // batteries; null another mode.
      private function topRow() : TopRow
      {
         if(this._gameType == this.GAME_MODE_RESEARCH)
         {
            return this.researchUnits;
         }
         if(this._gameType == this.GAME_MODE_CATCH_BATTERY)
         {
            return this.catchRow;
         }
         return this._gameType == this.GAME_MODE_ARTEFACT_HUNT ? this.huntRow : null;
      }

      // The mode's row follows the indicator every frame (onResearchFrame), centring the visible
      // bars on the actual viewport: timeline labels can change width after generic layout offsets
      // were measured, and the row must not wait for a resize to settle.
      private function followTopRow() : void
      {
         this.researchUnits.addEventListener(Event.ENTER_FRAME,this.onResearchFrame);
         if(this.progress_indicator.layoutData)
         {
            this.progress_indicator.layoutData.alignH = "none";
         }
      }

      // The mode's row centred under Team Deathmatch's bars and the timer, measured
      // in the indicator's own space (its origin is its centre). The mode's
      // respawn and pre-match countdowns get a separate row below it.
      private function placeTopRow() : void
      {
         var row:TopRow = this.topRow();
         if(row == null)
         {
            this.followIndicator();
            return;
         }
         var space:DisplayObject = this.progress_indicator;
         var bars:Rectangle = null;
         var part:DisplayObject;
         var parts:Array = [this.progress_indicator.team_1_score,this.progress_indicator.team_2_score,this.progress_indicator.match_time_2_tdm,
            this.progress_indicator.team1LastPlayers,this.progress_indicator.team2LastPlayers];
         var top:Number = 0;
         for each(part in parts)
         {
            if(part != null && part.visible)
            {
               bars = bars == null ? part.getBounds(space) : bars.union(part.getBounds(space));
            }
         }
         if(bars != null)
         {
            top = bars.bottom;
         }
         _researchX = bars == null ? 0 : bars.x + bars.width / 2;
         _researchY = top + (row == this.researchUnits ? ResearchUnits.TOP : ArtefactHuntRow.TOP);
         this.followIndicator();
      }

      // Centre Research on the live viewport, including before the first
      // resize. Layout owns the vertical position; the points follow the bars.
      private function followIndicator() : void
      {
         var row:TopRow = this.topRow();
         if(row != null)
         {
            row.followIndicator(this.progress_indicator,this._researchX,this._researchY);
         }
         else if(this._gameType == this.GAME_MODE_ARMS_RACE && this.progress_indicator.stage != null)
         {
            var clock:Rectangle = this.progress_indicator.match_time_2_tdm.getBounds(this.progress_indicator);
            TopRow.centreIndicator(this.progress_indicator,clock.x + clock.width / 2);
         }
      }

      // Every frame of a Research, an Artifact Hunt or a Catch the Battery match (set_game_type): the
      // layout moves the indicator at many calls (scores, messages, resizes), the row follows it;
      // Artifact Hunt's times and the batteries' returns run on between their updates.
      private function onResearchFrame(e:Event) : void
      {
         if(this._hunt != null)
         {
            this.huntRow.tick(getTimer());
            this.roundFade.update(this._hunt,getTimer());
         }
         if(this._catch != null)
         {
            this.catchRow.tick(getTimer());
         }
         this.followIndicator();
         this.placeResearchCountdowns();
      }

      private function placeResearchCountdowns() : void
      {
         var row:TopRow = this.topRow();
         if(row == null || !this.progress_indicator.respawn_time ||
            !this.progress_indicator.respawn_time.textField || !this.pregameInfo.layoutData)
         {
            return;
         }
         if(this._researchCountdowns == null)
         {
            this._researchCountdowns = new ResearchCountdownLayout(this.progress_indicator.respawn_time,this.pregameInfo);
         }
         this._researchCountdowns.place(row);
      }

      public function set_artifacts_progress(team:uint, value:uint) : void
      {
         this.progress_indicator.art_teams.team = team;
         this.progress_indicator.art_teams.set_progress(value,this._artifacts);
         if(team == Team.FIRST)
         {
            this.progress_indicator.team_1_progress.text = String(value);
         }
         else
         {
            this.progress_indicator.team_2_progress.text = String(value);
         }
         this.progress_indicator.team_1_progress.visible = this.progress_indicator.team_2_progress.visible = true;
      }
      
      // The view black (exe patch 196: a dead player whose corpse is shot, until the
      // respawn): DeathEyes' black, under the hud as its fading is; the hud's reset clears it.
      public function set_dead_black(on:Boolean) : void
      {
         this.deathEyes.black = on;
      }

      public function set_respawn_time(time:String) : void
      {
         this.deathEyes.countdown(time);
         this.progress_indicator.respawn_time.text = time;
         this.placeResearchCountdowns();
      }
      
      public function set_capture_progress(team:uint, text:String, value:uint) : void
      {
         if(this.progress_indicator.currentFrame == 1)
         {
            if(team == Team.SECOND)
            {
               this.progress_indicator.team_1_progress.text = text;
               this.progress_indicator.capture_progress_bar_team_1.value = value;
            }
            else
            {
               this.progress_indicator.team_2_progress.text = text;
               this.progress_indicator.capture_progress_bar_team_2.value = value;
            }
         }
         else if(this.progress_indicator.currentFrame == 2)
         {
            this.progress_indicator.capture_progress_bar.percent = value;
         }
         else if(this.progress_indicator.currentFrame == 3)
         {
            if(team == Team.SECOND)
            {
               this.progress_indicator.capture_progress_bar.percent = value;
               this.progress_indicator.team_1_progress.text = text;
            }
            else
            {
               this.progress_indicator.capture_progress_bar.percent = 100 - value;
               this.progress_indicator.team_2_progress.text = text;
            }
         }
      }
      
      public function on_hit(value:Object) : void
      {
         var angle:Number = (value.direction);
         var amount:Number = (value.amount);
         var point:Point = new Point(Math.cos(angle),Math.sin(angle));
         this.damageInd.hit(point,amount,angle);
         this.mission.closeNote();
      }
      
      public function on_hit_v(x_component:Number, y_component:Number, amount:Number) : void
      {
         var point:Point = new Point(x_component,y_component);
         this.damageInd.hit(point,amount);
         this.mission.closeNote();
      }
      
      public function show_container_icon(value:uint) : void
      {
         this.container_icon.visible = true;
         this.container_icon.gotoAndStop(value + 1);
      }
      
      public function hide_container_icon() : void
      {
         this.container_icon.visible = false;
      }
      
      public function show_warning_indicator() : void
      {
         this.gameInfo.syncIcon.gotoAndPlay(1);
         this.gameInfo.syncIcon.arrowsContainer.gotoAndPlay(1);
      }
      
      public function set_crosshair_position(x:uint, y:uint) : void
      {
         this.crosshair.x = x / this.scaleFactor;
         this.crosshair.y = y / this.scaleFactor;
      }
      
      protected function sortEffects() : void
      {
         this.effectsDepth.sortOn("depth",Array.DESCENDING);
         for(var i:uint = 0; i < this.effectsDepth.length; i++)
         {
            this.effectContainer.setChildIndex(this.effectsDict[this.effectsDepth[i].target],i);
         }
      }
      
      private function create_grid() : void
      {
         addChild(this.grid_sprite);
         var gr:Graphics = this.grid_sprite.graphics;
         var rect:Rectangle;
         gr.clear();
         gr.lineStyle(1,6946681,1,false);
         var hh:int = this.stageHeight;
         var ww:int = this.stageWidth;
         var posX:int;
         var posY:int;
         posX = 50;
         gr.moveTo(50,0);
         gr.lineTo(50,hh);
         posX = ww / 2;
         gr.moveTo(posX,0);
         gr.lineTo(posX,hh);
         posX = ww - 50;
         gr.moveTo(posX,0);
         gr.lineTo(posX,hh);
         posY = 50;
         gr.moveTo(0,posY);
         gr.lineTo(ww,posY);
         posY = hh / 3;
         gr.moveTo(0,posY);
         gr.lineTo(ww,posY);
         posY = hh / 2;
         gr.moveTo(0,posY);
         gr.lineTo(ww,posY);
         posY = hh - hh / 3;
         gr.moveTo(0,posY);
         gr.lineTo(ww,posY);
         posY = hh - 50;
         gr.moveTo(0,posY);
         gr.lineTo(ww,posY);
      }
      
      protected function get stageWidth() : int
      {
         return stage.stageWidth / this.scaleFactor;
      }
      
      protected function get stageHeight() : int
      {
         return stage.stageHeight / this.scaleFactor;
      }
      
      private function onResize(event:Event) : void
      {
         if(stage.stageWidth / stage.stageHeight < 1.85)
         {
            scaleFactor = stage.stageWidth / this._superWidth;
         }
         else
         {
            scaleFactor = stage.stageHeight / this._superHeight;
         }
         scaleX = this.scaleFactor;
         scaleY = this.scaleFactor;
         if(this._stageLayer)
         {
            this._stageLayer.scaleX = this._stageLayer.scaleY = 1 / this.scaleFactor;
         }
         trace("HUD::finalScaleFactor::",this.scaleFactor);
         this.layout.setScaleFactor(this.scaleFactor);
         this.damageInd.scaleX = this.stageWidth / 1280;
         this.damageInd.scaleY = this.stageHeight / 720;
         this.placeEffects();
         this._keptLayer.place();
         this.deathEyes.place(stage.stageWidth,stage.stageHeight);
         this.roundFade.place(stage.stageWidth,stage.stageHeight);
         // The middle of the centre pixel in screen pixels (the crosshair is
         // drawn at 1:1, below): at a scale of 2 the half pixel in HUD units
         // was a whole pixel off.
         this.crosshair.x = (int(stage.stageWidth / 2) + 0.5) / this.scaleFactor;
         this.crosshair.y = (int(stage.stageHeight / 2) + 0.5) / this.scaleFactor;
         this.contextInfo2.layoutData.offsetV = this.stageHeight / 3;
         this.damageDebug.layoutData.offsetV = this.stageHeight / 4;
         if(this.chat.layoutData)
         {
            this.chat.layoutData.offsetV = -CHAT_FOOT;
         }
         this.hud_overlay.update(this.scaleFactor);
         this.crosshair.scaleX = this.crosshair.scaleY = 1 / this.scaleFactor;
         this._profilePanel.x = int(this.stageWidth - 594) / 2;
         this._profilePanel.y = int(this.stageHeight - 120);
         this.layout.reflow();
         this.placeTopRow();
         this.mission.scene.scaleX = this.mission.scene.scaleY = this.scaleFactor;
         this.mission.place(this.stageWidth,this.stageHeight);
      }
   }
}

