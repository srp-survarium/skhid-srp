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
   import survarium.modes.WarFaction;
   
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
      
      // Supplied Faction Wars kits carry the faction's dictionary key (WarFaction.ofKitName): its
      // name; null for ordinary profile names (kept literal, including names with markup).
      private function factionName(name:String) : String
      {
         var faction:int = WarFaction.ofKitName(name);
         return faction != Faction.NONE ? WarFaction.name(faction) : null;
      }

      public function get faction() : String
      {
         return _profiles && _profiles.length ? factionName(_profiles[0].name) : null;
      }

      // The supplied kits' faction, Faction.NONE with the player's own kits.
      public function get factionId() : int
      {
         return _profiles && _profiles.length ? WarFaction.ofKitName(_profiles[0].name) : Faction.NONE;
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
         while(i < this._profiles.length)
         {
            this._profiles[i].index = i;
            if(this._profiles[i].state == ProfileState.PREMIUM_ONLY)
            {
               this._profiles[i].label = Util.styledChar(Util.escapeHtml(this._profiles[i].name),"highlight");
               this._profiles[i].levelLabel = "";
               this._profiles[i].tipText = LocalizationData.getName("premium_profile_hint");
            }
            else
            {
               var side:String = factionName(this._profiles[i].name);
               var profileName:String;
               if(side && this._profiles.length == 2)
               {
                  this._profiles[i].levelLabel = "";
                  profileName = LocalizationData.getName(i == 0 ? "st_srp_hud_faction_wars_attack" : "st_srp_hud_faction_wars_support");
               }
               else
               {
                  this._profiles[i].levelLabel = this._profiles[i].state == ProfileState.INCOMPLETE ? "" : LocalizationData.getName("clan_players_level_label") + " " + Util.equipmentLevel(this._profiles[i].level).toString();
                  profileName = side ? side + " " + (i + 1) : this._profiles[i].name;
               }
               this._profiles[i].label = "«" + Util.escapeHtml(profileName) + "»";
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

