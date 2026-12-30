package survarium.gsearch
{
   import flash.display.MovieClip;
   import flash.events.Event;
   import flash.external.ExternalInterface;
   import flash.utils.getDefinitionByName;
   import scaleform.clik.controls.Button;
   import scaleform.clik.events.ButtonEvent;
   import survarium.buttons.CheckBoxIcon;
   import survarium.controls.Message;
   import survarium.controls.PlayerInfo;
   import survarium.controls.Transient;
   import survarium.data.LocalizationData;
   import survarium.constants.ClanState;
   import survarium.constants.MessageId;
   import survarium.player.LocalPlayerProfile;
   import survarium.rooms.RoomsWindow;
   
   public class MatchMakingSettings extends MovieClip
   {
      
      public static const TOURNAMENT_SELECTED:String = "tournamentSelected";
      
      public static const TOURNAMENT_DESELECTED:String = "tournamentDeselected";
      
      public var checkBoxPVP:Button;
      
      public var checkBoxPVE:Button;
      
      public var checkBoxRankBattle:CheckBoxIcon;
      
      public var checkBoxTournamentBattle:CheckBoxIcon;
      
      public var checkBoxTrainingBattle:Button;
      
      private var _enabled:Boolean = true;
      
      public var pvpGame:MovieClip;
      
      public var clanGame:MovieClip;
      
      public var freeGame:MovieClip;
      
      public var trainingGame:MovieClip;
      
      public var background:MovieClip;
      
      public var checkBoxClan:Button;
      
      public var checkBoxCharging:CheckBoxIcon;
      
      public var checkBoxTeam:CheckBoxIcon;
      
      private var _selectCall:Boolean = false;
      
      private var botsGame:MovieClip;
      
      private var checkBoxBots:Button;
      
      public function MatchMakingSettings()
      {
         super();
         stop();
         LocalizationData.addCallback(this.initLocal,"label_status");
         addEventListener(Event.RENDER,this.configUI);
      }
      
      private function configUI(event:Event) : void
      {
         removeEventListener(Event.RENDER,this.configUI);
         checkBoxClan = this.clanGame.checkBoxClan;
         checkBoxRankBattle = this.clanGame.checkBoxRankBattle;
         checkBoxTournamentBattle = this.clanGame.checkBoxTournamentBattle;
         checkBoxTrainingBattle = this.trainingGame.checkBoxTrainingBattle;
         checkBoxPVP = this.pvpGame.checkBoxPVP;
         checkBoxCharging = this.pvpGame.checkBoxCharging;
         checkBoxTeam = this.pvpGame.checkBoxTeam;
         checkBoxPVE = this.freeGame.checkBoxPVE;
         this.checkBoxClan.enabled = this.checkBoxPVP.enabled = false;
         this.checkBoxPVP.selected = true;
         this.checkBoxCharging.iconIndex = 6;
         this.checkBoxTeam.iconIndex = 0;
         this.checkBoxRankBattle.iconIndex = 1;
         this.checkBoxTournamentBattle.iconIndex = 4;
         this.addBots();
         this.updateLayout();
      }
      
      public function setEnabled(value:Boolean) : void
      {
         _enabled = value;
         this.updateButtonEnabled();
      }
      
      public function selectClanMatchCheckbox() : void
      {
         _selectCall = true;
         this.setTournamentResult(true);
         dispatchEvent(new Event(TOURNAMENT_SELECTED));
      }
      
      public function deselectClanMatchCheckbox() : void
      {
         _selectCall = false;
         this.setTournamentResult(true);
         dispatchEvent(new Event(TOURNAMENT_DESELECTED));
      }
      
      public function updateClanStatus() : void
      {
         this.updateButtonEnabled();
      }
      
      public function updateSquadStatus() : void
      {
         this.updateButtonEnabled();
      }
      
      protected function updateButtonEnabled() : void
      {
         var canPlayClan:Boolean = (PlayerInfo.clanState == ClanState.OVERVIEW || PlayerInfo.clanState == ClanState.MANAGE) && !PlayerInfo.isInSquad;
         this.checkBoxPVP.enabled = this.checkBoxClan.enabled = this._enabled && canPlayClan;
         if(!canPlayClan)
         {
            if(this.checkBoxClan.selected)
            {
               this.checkBoxClan.selected = false;
               this.checkBoxPVP.selected = true;
               _selectCall = false;
               dispatchEvent(new Event(TOURNAMENT_DESELECTED));
            }
         }
         this.updateLayout();
         this.updateBots();
      }
      
      private function updateLayout() : void
      {
         trace("updateLayout",this.checkBoxPVP.selected,this.checkBoxClan.selected);
         this.checkBoxCharging.visible = this.checkBoxTeam.visible = this.checkBoxPVP.selected;
         this.checkBoxRankBattle.visible = this.checkBoxTournamentBattle.visible = this.checkBoxClan.selected;
         this.pvpGame.sectionBack.height = this.checkBoxPVP.selected == true ? 100 : 41;
         this.clanGame.sectionBack.height = this.checkBoxClan.selected == true ? 100 : 41;
         this.botsGame.y = int(this.pvpGame.y + this.pvpGame.sectionBack.height);
         this.freeGame.y = int(this.botsGame.y + this.botsGame.sectionBack.height);
         this.clanGame.y = int(this.freeGame.y + this.freeGame.sectionBack.height);
         this.trainingGame.y = int(this.clanGame.y + this.clanGame.sectionBack.height);
         this.background.height = this.trainingGame.y + this.trainingGame.sectionBack.height + 10;
      }
      
      protected function initLocal(value:String) : void
      {
         this.checkBoxPVP.label = LocalizationData.getName("match_settings_checkbox_PVP").toUpperCase();
         this.checkBoxClan.label = LocalizationData.getName("match_settings_clan_match").toUpperCase();
         this.checkBoxPVE.label = LocalizationData.getName("match_settings_checkbox_PVE").toUpperCase();
         this.checkBoxTrainingBattle.label = LocalizationData.getName("match_settings_checkbox_training_match").toUpperCase();
         this.checkBoxTournamentBattle.label = LocalizationData.getName("match_settings_checkbox_tournament_match");
         this.checkBoxCharging.label = LocalizationData.getName("match_settings_checkbox_battery_charge");
         this.checkBoxTeam.label = LocalizationData.getName("match_settings_checkbox_team_match");
         this.checkBoxRankBattle.label = LocalizationData.getName("match_settings_checkbox_rank_match");
         this.checkBoxTrainingBattle.focusable = this.checkBoxPVP.focusable = this.checkBoxTournamentBattle.focusable = false;
         this.checkBoxRankBattle.selected = false;
         this.checkBoxPVP.addEventListener(ButtonEvent.CLICK,this.onTournamentSelected);
         this.checkBoxClan.addEventListener(ButtonEvent.CLICK,this.onTournamentSelected);
         this.checkBoxPVP.tooltipRendererName = "SrvTextHintRenderer";
         this.checkBoxCharging.tooltipRendererName = "SrvTextHintRenderer";
         this.checkBoxTeam.tooltipRendererName = "SrvTextHintRenderer";
         this.checkBoxPVE.tooltipRendererName = "SrvTextHintRenderer";
         this.checkBoxClan.tooltipRendererName = "SrvTextHintRenderer";
         this.checkBoxRankBattle.tooltipRendererName = "SrvTextHintRenderer";
         this.checkBoxTournamentBattle.tooltipRendererName = "SrvTextHintRenderer";
         this.checkBoxTrainingBattle.tooltipRendererName = "SrvTextHintRenderer";
         this.checkBoxPVP.data = {name:LocalizationData.getName("match_settings_checkbox_PVP_hint")};
         this.checkBoxCharging.data = {name:LocalizationData.getName("match_settings_checkbox_battery_charge_hint")};
         this.checkBoxTeam.data = {name:LocalizationData.getName("match_settings_checkbox_team_match_hint")};
         this.checkBoxPVE.data = {name:LocalizationData.getName("match_settings_checkbox_PVE_hint")};
         this.checkBoxClan.data = {name:LocalizationData.getName("match_settings_checkbox_clan_match_hint")};
         this.checkBoxRankBattle.data = {name:LocalizationData.getName("match_settings_checkbox_rank_match_hint")};
         this.checkBoxTournamentBattle.data = {name:LocalizationData.getName("match_settings_checkbox_tournament_match_hint")};
         this.checkBoxTrainingBattle.data = {name:LocalizationData.getName("match_settings_checkbox_training_match_hint")};
         this.updateBots();
      }
      
      public function setTournamentResult(accepted:Boolean) : void
      {
         var clanSelected:Boolean = accepted == true ? this._selectCall : !this._selectCall;
         trace("setTournamentResult::",clanSelected,accepted,this._selectCall);
         this.checkBoxClan.selected = clanSelected;
         this.checkBoxPVP.selected = !this.checkBoxClan.selected;
         this.updateLayout();
      }
      
      protected function showCloseMessage() : void
      {
         var messageData:Object = {
            text:LocalizationData.getName(PlayerInfo.isCommander ? "clan_window_close_message_commander" : "clan_window_close_message"),
            onYes:this.closeWindow,
            label_ok:LocalizationData.getName("ok"),
            label_cancel:LocalizationData.getName("cancel")
         };
         Message.showMessage("apply",messageData,true,MessageId.AUTO,true);
      }
      
      protected function closeWindow() : void
      {
         trace("TW::closeWindow");
         this.deselectClanMatchCheckbox();
         var clanSelected:Boolean = this.checkBoxClan.selected;
         trace("checkbox_tournament_match_clicked",clanSelected);
         ExternalInterface.call("checkbox_tournament_match_clicked",clanSelected);
      }
      
      private function onTournamentSelected(event:ButtonEvent) : void
      {
         trace("onTournamentSelected");
         if(event.target == this.checkBoxPVP)
         {
            this.checkBoxClan.selected = !this.checkBoxPVP.selected;
         }
         var clanSelected:Boolean = this.checkBoxClan.selected;
         _selectCall = clanSelected;
         if(this.checkBoxClan.selected)
         {
            dispatchEvent(new Event(TOURNAMENT_SELECTED));
         }
         else
         {
            this.checkBoxPVP.selected = false;
            this.checkBoxClan.selected = true;
            this.showCloseMessage();
            this.updateLayout();
            return;
         }
         this.updateLayout();
         trace("checkbox_tournament_match_clicked",clanSelected,this._selectCall);
         ExternalInterface.call("checkbox_tournament_match_clicked",clanSelected);
      }
      
      // "Player vs Bots" under PvP: a line that opens the rooms' New room with bots chosen
      // (RoomsWindow.newRoomWithBots), of the training match's symbol; greyed with the reason in its
      // tip while no room can be made, or the server plays no match with bots.
      private function addBots() : void
      {
         var Section:Class = getDefinitionByName("top_fla.trainingGame_44") as Class;
         this.botsGame = new Section() as MovieClip;
         this.botsGame.name = "botsGame";
         this.botsGame.x = this.trainingGame.x;
         addChild(this.botsGame);
         this.checkBoxBots = this.botsGame.checkBoxTrainingBattle as Button;
         this.checkBoxBots.focusable = false;
         this.checkBoxBots.tooltipRendererName = "SrvTextHintRenderer";
         this.checkBoxBots.addEventListener(ButtonEvent.CLICK,this.onBots);
      }
      
      // As it can be used now: told by the top bar as the settings open.
      public function updateBots() : void
      {
         if(this.checkBoxBots == null)
         {
            return;
         }
         var allowed:Boolean = LocalPlayerProfile.mayCreate();
         var why:String = allowed ? "" : LocalPlayerProfile.reasons();
         if(allowed && RoomsWindow.me != null && RoomsWindow.me.botsOff())
         {
            allowed = false;
            why = LocalizationData.getName("st_srp_pvb_off");
         }
         this.checkBoxBots.label = LocalizationData.getName("st_srp_pvb_title").toUpperCase();
         this.checkBoxBots.data = {name:why != "" ? why : LocalizationData.getName("st_srp_pvb_hint")};
         this.checkBoxBots.enabled = this._enabled && allowed;
         // a greyed one shows its tip too
         this.checkBoxBots.mouseEnabled = true;
         this.checkBoxBots.selected = false;
      }
      
      private function onBots(event:ButtonEvent) : void
      {
         // as it is now: the settings may have been open since before the list of maps was in
         this.updateBots();
         if(!this.checkBoxBots.enabled || RoomsWindow.me == null)
         {
            return;
         }
         Transient.closeAll();
         RoomsWindow.me.newRoomWithBots();
      }
   }
}
