package survarium.player
{
   import flash.display.MovieClip;
   import flash.events.Event;
   import flash.external.ExternalInterface;
   import flash.text.TextField;
   import scaleform.clik.controls.ButtonBar;
   import scaleform.clik.data.DataProvider;
   import scaleform.clik.events.IndexEvent;
   import survarium.Util;
   import survarium.constants.Events;
   import survarium.constants.Faction;
   import survarium.constants.ProfileState;
   import survarium.data.LocalizationData;
   
   public class ProfileSelector extends MovieClip
   {
      
      public var local:Boolean = true;
      
      public var tabPage:ButtonBar;
      
      public var selectedTabGlow:MovieClip;
      
      protected var _profiles:Array = [];
      
      protected var _selectedProfile:uint = 0;
      
      public function ProfileSelector()
      {
         super();
         this.selectedTabGlow.mouseEnabled = false;
         this.selectedTabGlow.visible = false;
      }
      
      // Supplied Faction Wars kits carry the faction's dictionary key: its faction, Faction.NONE for
      // ordinary profile names (kept literal, including names with markup).
      private static function kitFaction(name:String) : int
      {
         switch(name)
         {
            case "st_srp_hud_scavengers_faction":
               return Faction.SCAVENGERS;
            case "st_srp_hud_black_market_faction":
               return Faction.BLACK_MARKET;
            case "st_srp_hud_renaissance_faction":
               return Faction.RENAISSANCE;
            case "st_srp_hud_border_faction":
               return Faction.BORDER;
            default:
               return Faction.NONE;
         }
      }

      private function factionName(name:String) : String
      {
         return kitFaction(name) != Faction.NONE ? LocalizationData.getName(name) : null;
      }

      public function get faction() : String
      {
         return _profiles && _profiles.length ? factionName(_profiles[0].name) : null;
      }

      // The supplied kits' faction (its emblem), Faction.NONE with the player's own kits.
      public function get factionId() : int
      {
         return _profiles && _profiles.length ? kitFaction(_profiles[0].name) : Faction.NONE;
      }

      public function getSelectedProfileData() : Object
      {
         return this._profiles[this._selectedProfile];
      }
      
      public function getProfileData(value:uint) : Object
      {
         return this._profiles[value];
      }
      
      public function selectProfile(value:uint) : void
      {
         _selectedProfile = value;
         trace("PS:selectProfile",value,this.tabPage.selectedIndex);
         this.tabPage.removeEventListener(IndexEvent.INDEX_CHANGE,this.onProfileSelected);
         if(this.tabPage.selectedIndex != value)
         {
            this.tabPage.selectedIndex = value;
            this.tabPage.validateNow();
         }
         this.tabPage.addEventListener(IndexEvent.INDEX_CHANGE,this.onProfileSelected);
         this.updateTabGlow();
         dispatchEvent(new Event(Events.PROFILE_SELECTED));
         trace("PS:selectProfile:End");
      }

      // A key 1, 2 or 3 on the kit screen (index 0, 1 or 2): as a click on that kit's tab. A
      // kit that cannot be played, or the one already chosen, does nothing, as a click.
      public function pickByKey(index:uint) : void
      {
         if(index >= this._profiles.length || !this._profiles[index].enabled || index == this.tabPage.selectedIndex)
         {
            return;
         }
         this.tabPage.selectedIndex = index;
         this.tabPage.validateNow();
      }

      private function updateTabGlow() : void
      {
         this.selectedTabGlow.visible = true;
         this.selectedTabGlow.x = this.tabPage.x + this.tabPage.selectedIndex * this.tabPage.buttonWidth - 51;
      }
      
      public function setupProfiles(p:Array) : void
      {
         _profiles = p;
         trace("PL::setupProfiles",this._profiles);
         var i:uint = 0;
         var profileName:String;
         while(i < this._profiles.length)
         {
            this._profiles[i].index = i;
            var side:String = factionName(this._profiles[i].name);
            profileName = "«" + Util.escapeHtml(side ? side + " " + (i + 1) : this._profiles[i].name) + "»";
            if(this._profiles[i].state == ProfileState.PREMIUM_ONLY)
            {
               this._profiles[i].label = Util.styledChar(Util.escapeHtml(this._profiles[i].name),"highlight");
               this._profiles[i].levelLabel = "";
               this._profiles[i].tipText = LocalizationData.getName("premium_profile_hint");
            }
            else
            {
               this._profiles[i].levelLabel = this._profiles[i].state == ProfileState.INCOMPLETE ? "" : LocalizationData.getName("clan_players_level_label") + " " + Util.equipmentLevel(this._profiles[i].level).toString();
               if(side && this._profiles.length == 2)
               {
                  this._profiles[i].levelLabel = LocalizationData.getName(i == 0 ? "st_srp_hud_faction_wars_attack" : "st_srp_hud_faction_wars_support");
               }
               this._profiles[i].label = profileName;
               if(this._profiles[i].state == ProfileState.INCOMPLETE && this._profiles[i].hint_text)
               {
                  this._profiles[i].tipText = this._profiles[i].hint_text;
               }
               else
               {
                  this._profiles[i].tipText = this._profiles[i].label + "\n" + Util.styledChar(LocalizationData.getName("player_equipment_level") + " " + Util.equipmentLevel(this._profiles[i].level).toString(),"highlight");
               }
            }
            this._profiles[i].editable = this.local;
            trace("ProfileCreated",this._profiles[i].state);
            i++;
         }
         this.tabPage.removeEventListener(IndexEvent.INDEX_CHANGE,this.onProfileSelected);
         this.tabPage.dataProvider = new DataProvider(this._profiles);
         this.tabPage.validateNow();
         this.tabPage.addEventListener(IndexEvent.INDEX_CHANGE,this.onProfileSelected);
      }
      
      protected function acceptCreateProfie(value:TextField = null) : void
      {
      }
      
      protected function onProfileSelected(e:Event) : void
      {
         trace("PS:onProfileSelected",this.tabPage.selectedIndex);
         if(this.tabPage.selectedIndex != -1)
         {
            _selectedProfile = this.tabPage.selectedIndex;
            if(this.local)
            {
               stackTrace("calledProfileSelected");
               trace("ExternalInterface.call profile_changed");
               ExternalInterface.call("profile_changed",this.tabPage.selectedIndex);
            }
            dispatchEvent(new Event(Events.PROFILE_SELECTED));
         }
         this.updateTabGlow();
      }
   }
}

