package survarium.controls
{
   import flash.display.DisplayObjectContainer;
   import flash.display.InteractiveObject;
   import flash.display.MovieClip;
   import flash.display.Sprite;
   import flash.events.Event;
   import flash.events.MouseEvent;
   import flash.geom.Rectangle;
   import flash.text.StyleSheet;
   import flash.text.TextField;
   import flash.text.TextFieldAutoSize;
   import scaleform.clik.data.DataProvider;
   import scaleform.clik.interfaces.IDataRenderer;
   import survarium.Util;
   import survarium.constants.Colors;
   import survarium.data.BonusOrder;
   import survarium.item.ItemFactory;
   import survarium.item.ModificationRolls;
   import survarium.data.PropertiesDescriptor;
   import survarium.item.ItemDetailsView;
   import survarium.item.WeaponMovement;
   import survarium.player.LocalPlayerProfile;
   import survarium.player.MatchEffects;
   import survarium.core.Icon;
   import survarium.data.IconContainer;
   import survarium.data.ItemData;
   import survarium.data.ItemDescriptor;
   import survarium.data.PropertiesDescriptor;
   import survarium.item.ModificationRolls;
   import survarium.data.LocalizationData;
   import survarium.upgrade.UpgradeWindow;
   import survarium.upgrade.SightPlace;
   import survarium.upgrade.ReticleChoice;
   import survarium.upgrade.ReticlePreview;
   import survarium.constants.CosmeticSlot;
   import survarium.constants.ItemCategory;
   import survarium.constants.ItemPlace;
   import survarium.constants.ItemRank;
   import survarium.constants.SuperCategory;
   
   public class ItemInfoRenderer extends Sprite implements IDataRenderer
   {

      // The pointer came onto the card's bonus lines, and left them (its lines say on hover what
      // they do: the lobby keeps the card while the pointer is on them, LobbyMenu.leaveItemHint).
      public static const LINES_POINTED:String = "cardLinesPointed";

      public static const LINES_LEFT:String = "cardLinesLeft";
      
      public var topBlackContainer:MovieClip;
      
      public var orangeOverlay:MovieClip;
      
      public var itemCompare:ItemCompare;
      
      public var modifiersList:ButtonBarDynam;
      
      public var defaultModifiersList:ButtonBarDynam;
      
      public var criticalModifiersList:ButtonBarDynam;
      
      public var bottomLine:MovieClip;
      
      public var propsTopLine:MovieClip;
      
      public var propsBottomLine:MovieClip;
      
      public var criticalSeparator:MovieClip;
      
      public var bottomBackContainer:MovieClip;
      
      public var background:MovieClip;
      
      public var overBackground:MovieClip;
      
      public var defaultModfiersBack:MovieClip;
      
      public var manufacturerIcon:Sprite;
      
      public var itemAmmoName:FixedText;
      
      public var itemName:FixedText;
      
      public var textFieldItemLevel:TextField;
      
      public var textFieldStatus:TextField;
      
      public var textFieldDescription:TextField;
      
      protected var _data:Object = null;
      
      protected var _spr:Sprite = new Sprite();
      
      protected var _displayOrange:Boolean = false;

      // The card's detail rows (ItemDetailsView.read): a weapon's or a round's; null for others.
      private var _details:Object;
      private var _detailsText:ItemDetailsView;
      private var _detailsMode:String = "none";

      // An attachment's card: its stats are bonus lines under the title, and the guns it
      // fits (textFieldDescription) a section of their own under them.
      private var _attachmentStats:Array = [];
      
      public function ItemInfoRenderer()
      {
         super();
         this.init();
         addEventListener(Event.ADDED_TO_STAGE,detailsAdded,false,0,true);
         addEventListener(Event.REMOVED_FROM_STAGE,detailsRemoved,false,0,true);
      }

      private function detailsAdded(e:Event) : void
      {
         addEventListener(Event.ENTER_FRAME,detailsFrame,false,0,true);
      }

      private function detailsRemoved(e:Event) : void
      {
         removeEventListener(Event.ENTER_FRAME,detailsFrame);
      }

      private function detailsFrame(e:Event) : void
      {
         var mode:String = detailsMode();
         if(mode == _detailsMode) return;
         itemCompare.refreshComparison();
         updateDetailsText();
         if(_data is ItemData) fillModifiers();
         layoutDetails();
         dispatchEvent(new Event(Event.RESIZE));
      }

      // What the card shows: its rows (none, compact or expanded with Shift), neutral colours
      // (Ctrl), a weapon's or a medicine's stats in a match (Alt, docs/notes/alt-weapon-stats.md).
      private function detailsMode() : String
      {
         if(_data == null) return "none";
         var rows:String = _details == null ? "none" : MainScene.isShift ? "expanded" : "compact";
         return rows + (MainScene.isCtrl ? "-neutral" : "") + (MainScene.isAlt && MatchEffects.covers(_data) ? "-match" : "");
      }

      private function updateDetailsText() : void
      {
         _detailsMode = detailsMode();
         if(_detailsText == null && _details != null)
         {
            _detailsText = new ItemDetailsView();
            _detailsText.mouseEnabled = _detailsText.mouseChildren = false;
            addChild(_detailsText);
         }
         if(_detailsText != null)
         {
            _detailsText.visible = _details != null;
            var effects:MatchEffects = LocalPlayerProfile.heldMatchEffects(_data);
            _detailsText.show(effects == null ? _details : ItemDetailsView.read(_data,effects),MainScene.isShift,itemCompare,effects);
         }
      }

      // Transfer the native warning graphics without leaving the full item's
      // deferred comparison layout attached to them.
      public static function warningSkin() : ItemInfoRenderer
      {
         var skin:ItemInfoRenderer = new InventoryItemHint();
         skin.itemCompare.removeEventListener(Event.RESIZE,skin.layoutDetails);
         return skin;
      }
      
      override public function get width() : Number
      {
         return this.background.width;
      }
      
      override public function set width(value:Number) : void
      {
         super.width = value;
      }
      
      protected function set sellerIcon(value:Sprite) : void
      {
         if(this.manufacturerIcon.numChildren)
         {
            this.manufacturerIcon.removeChildAt(0);
         }
         if(this.manufacturerIcon && value)
         {
            this.manufacturerIcon.addChild(value);
         }
      }
      
      protected function init() : void
      {
         var styleSheet:StyleSheet = new StyleSheet();
         var style:Object;
         style = new Object();
         style.color = "#b3ea97";
         styleSheet.setStyle("current",style);
         style = new Object();
         style.color = "#D79342";
         styleSheet.setStyle("yellow",style);
         style = new Object();
         style.color = "#4A4C4B";
         styleSheet.setStyle("gray",style);
         this.itemAmmoName.textField.styleSheet = styleSheet;
         this.modifiersList.setMaxFit(true);
         this.defaultModifiersList.setMaxFit(true);
         // No defects ("critical damages"): items never wear (the owner, 2026-11-08); their list and
         // separator, timeline children, stay hidden.
         this.criticalModifiersList.visible = false;
         this.criticalSeparator.visible = false;
         this.itemCompare.addEventListener(Event.RESIZE,this.layoutDetails);
         addChildAt(this._spr,5);
         // Only the bonus lines take the pointer, each its explanation on hover (ModificationRolls.explain);
         // the rest of the card lets it through to the rows and slots under it, as the whole card did.
         mouseEnabled = false;
         for(var i:int = 0; i < numChildren; i++)
         {
            var child:InteractiveObject = getChildAt(i) as InteractiveObject;
            if(child == null || lineLists().indexOf(child) >= 0) continue;
            child.mouseEnabled = false;
            if(child is DisplayObjectContainer) (child as DisplayObjectContainer).mouseChildren = false;
         }
         for each(var lines:ButtonBarDynam in lineLists())
         {
            lines.addEventListener(MouseEvent.ROLL_OVER,this.linesPointed,false,0,true);
            lines.addEventListener(MouseEvent.ROLL_OUT,this.linesLeft,false,0,true);
            // A line is read, not pressed: no press reaches it (its bar would select it).
            lines.addEventListener(MouseEvent.MOUSE_DOWN,this.noPress,true,0,true);
         }
      }

      // The lists of bonus lines: built-in, rolled.
      private function lineLists() : Array
      {
         return [this.defaultModifiersList,this.modifiersList];
      }

      private function linesPointed(e:MouseEvent) : void
      {
         dispatchEvent(new Event(LINES_POINTED));
      }

      private function linesLeft(e:MouseEvent) : void
      {
         dispatchEvent(new Event(LINES_LEFT));
      }

      private function noPress(e:MouseEvent) : void
      {
         e.stopPropagation();
      }

      // Whether the stage point (x, y) is on one of the card's bonus lines shown.
      public function linesAt(x:Number, y:Number) : Boolean
      {
         if(stage == null) return false;
         for each(var lines:ButtonBarDynam in lineLists())
         {
            if(lines.visible && lines.hitTestPoint(x,y,true)) return true;
         }
         return false;
      }
      
      // Magazine lines are comparisons, never modifiers to apply a second time.
      private static function magazineLine(stat:Object) : String
      {
         var delta:Number = stat.percent != undefined ? stat.percent : stat.delta;
         var signed:String = delta > 0 ? "+" : "";
         var heading:String = LocalizationData.getName(stat.label);
         if(stat.gun) heading += " (" + stat.gun + ")";
         heading += ": ";
         if(stat.percent != undefined)
            return heading + Util.styledChar(signed + delta + "%",delta < 0 ? "green" : "red");
         var rounds:Boolean = stat.rounds != undefined;
         var value:String = rounds ? String(stat.rounds) : LocalizationData.format("st_srp_unit_seconds",(stat.ms / 1000).toFixed(2));
         var diff:String = rounds ? signed + delta : LocalizationData.format("st_srp_unit_seconds",signed + (delta / 1000).toFixed(2));
         var better:Boolean = rounds ? delta > 0 : delta < 0;
         return heading + value + " " + Util.styledChar("(" + diff + ")",better ? "green" : "red");
      }

      protected function sortModifiers(regularModifiers:Array, defaultModifiers:Array) : void
      {
         var allModifiers:Array = this._data.modifiers != null ? this._data.modifiers : [];
         var icons:IconContainer = IconContainer.getInstance("modifiers");
         // Held Alt: a bonus line a match changes (a weapon's movement under Bear Arms) as a match has it.
         var effects:MatchEffects = LocalPlayerProfile.heldMatchEffects(_data);
         var i:uint = 0;
         var modifier:Object;
         var modifierIcon:Icon;
         var entry:Object;
         // a muzzle device's or a grip's stats: built-in lines as the game's weapon roll of each key shows
         // them, its icon and its words (the owner, 2026-11-22: "exactly this one: 'Item slots: +1'")
         if(!_data.isWeapon)
         {
            var properties:PropertiesDescriptor = PropertiesDescriptor.getPropertiesDescriptor("properties");
            for each(var stat:Object in _attachmentStats)
            {
               if(stat.delta != undefined || stat.percent != undefined)
               {
                  defaultModifiers.push({icon:icons.getIcon(36),label:magazineLine(stat)});
                  continue;
               }
               if(stat.frames)
               {
                  // The paired reload alternates clips. These are elapsed times, never a roll
                  // to add to the weapon. Each delta compares like with like at base speed.
                  var delta:int = int(stat.frames) - int(stat.baseFrames);
                  var duration:String = LocalizationData.format("st_srp_unit_seconds",(stat.frames / 30).toFixed(1));
                  var difference:String = LocalizationData.format("st_srp_unit_seconds",(delta > 0 ? "+" : "") + (delta / 30).toFixed(1));
                  defaultModifiers.push({
                     icon:icons.getIcon(stat.icon),
                     label:LocalizationData.getName(stat.label) + ": " + duration + " " + Util.styledChar("(" + difference + ")",delta < 0 ? "green" : "red"),
                     name:LocalizationData.getName("st_srp_paired_hint")
                  });
                  continue;
               }
               if(Boolean(stat.label))
               {
                  // a line with no stat (a flash hider's): its icon and its words
                  defaultModifiers.push({icon:icons.getIcon(stat.icon),label:LocalizationData.getName(stat.label)});
                  continue;
               }
               // the roll's line gives the value and its colour, `words` the name of what it is a share of
               var description:Object = properties.getPropertyDescription(stat.prop);
               var words:Object = properties.getPropertyDescription(stat.words);
               var share:Number = Number(stat.share);
               if(!description || !words)
               {
                  continue;
               }
               defaultModifiers.push({
                  icon:icons.getIcon(stat.icon),
                  label:words.prop_name + ": " + Util.styledChar(ModificationRolls.format(description,share),ModificationRolls.style(description,stat.prop,share)),
                  name:ModificationRolls.explain([{prop_id:stat.words}])
               });
            }
         }
         // the built-in lines, {prop, entry}: the item's own, then what the skills add to it
         var builtIn:Array = [];
         while(i < allModifiers.length)
         {
            modifier = allModifiers[i];
            modifierIcon = icons.getIcon(modifier.icon);
            entry = {
               icon:modifierIcon,
               label:effects == null ? modifier.textValue : WeaponMovement.inMatch(_data,modifier,effects),
               name:ModificationRolls.explain(modifier.props)
            };
            if(modifier.isDefault)
            {
               builtIn.push({prop:int(modifier.props[0].prop_id),entry:entry});
            }
            else
            {
               regularModifiers.push(entry);
            }
            i++;
         }
         // An oxygen tank: what the tank skills add, as a built-in bonus reads.
         var names:PropertiesDescriptor = PropertiesDescriptor.getPropertiesDescriptor("properties");
         for each(var bonus:Object in MatchEffects.tankBonuses(_data))
         {
            var description:Object = names.getPropertyDescription(bonus.prop_id);
            if(description == null) continue;
            builtIn.push({prop:int(bonus.prop_id),entry:{icon:icons.getIcon(bonus.icon),label:description.prop_name + ": " + Util.styledChar(ModificationRolls.format(description,bonus.value),ModificationRolls.style(description,bonus.prop_id,bonus.value)),name:ModificationRolls.explain([bonus])}});
         }
         for each(entry in inBonusOrder(builtIn))
         {
            defaultModifiers.push(entry);
         }
      }

      // The entries of `lines` ({prop, entry}) in the one order of the built-in lines (BonusOrder),
      // those of one property as they came. A line whose property has no row is an error: it is
      // never drawn last (a skill's line went last so, 2026-11-23).
      private static function inBonusOrder(lines:Array) : Array
      {
         var out:Array = [];
         var placed:Object = {};
         for each(var row:Object in BonusOrder.lines)
         {
            placed[row.prop] = true;
            for each(var line:Object in lines)
            {
               if(line.prop == row.prop) out.push(line.entry);
            }
         }
         for each(line in lines)
         {
            if(!placed[line.prop]) throw new Error("built-in line of property " + line.prop + ": no row in BonusOrder");
         }
         return out;
      }
      
      public function displayOrange(show:Boolean) : void
      {
         _displayOrange = show;
      }
      
      public function displaylabel(show:Boolean) : void
      {
         this.textFieldStatus.visible = show;
      }
      
      // A badge beside each fitted sight on the floating weapon card. Locate the
      // second row after wrapping the first, which can span several translated lines.
      private function showReticles(item:ItemData) : void
      {
         var scope:ItemData = item && item.isWeapon ? UpgradeWindow.attachedScope(item) as ItemData : item;
         var second:ItemData = item && item.isWeapon ? UpgradeWindow.attachedIn(item,CosmeticSlot.SECOND_SIGHT) as ItemData : null;
         var mainChoice:ReticleChoice = scope && scope.descriptor <= ItemPlace.INVENTORY ? scope.reticle : null;
         var secondChoice:ReticleChoice = second ? second.reticle : null;
         var field:TextField = textFieldDescription;
         // The label's visual centre is 10.5 units below the field top.
         // Keep that baseline independent of the badge diameter.
         var centre:Number = field.visible ? field.y + 10.5 : 44;
         var next:Number = centre;
         if(mainChoice || secondChoice)
         {
            field.x = 41;
            field.width = 204;
            if(secondChoice && (scope || UpgradeWindow.stockScopes[item.dictId]))
            {
               var start:int = field.text.search(/[\r\n]/) + 1;
               var first:Rectangle = field.getCharBoundaries(0);
               var bounds:Rectangle = start > 0 ? field.getCharBoundaries(start) : null;
               next += first && bounds && bounds.y > first.y ? bounds.y - first.y : field.getLineMetrics(0).height;
            }
         }
         // Leave a gap even for adjacent unwrapped sight names.
         var diameter:Number = mainChoice && secondChoice && next > centre + 1 ? Math.min(24,next - centre - 1) : 24;
         ReticlePreview.badge(this,mainChoice,22,centre,diameter);
         ReticlePreview.badge(this,secondChoice,22,next,diameter,"secondReticleBadge");
      }

      protected function scopeHintText(item:ItemData) : String
      {
         var scope:Object = null;
         var weaponIds:Array = null;
         var names:Array = null;
         var weaponName:String = null;
         var weaponDescription:Object = null;
         var i:int = 0;
         var hint:String = "";
         if(item.isWeapon)
         {
            // what the weapon holds, each kind under its own heading: the scope (or its stock one), the
            // muzzle device, the grip
            var lines:Array = [];
            var module:Object = null;
            scope = UpgradeWindow.attachedScope(item);
            if(Boolean(scope))
            {
               lines.push(scope.name);
            }
            else if(Boolean(UpgradeWindow.stockScopes[item.dictId]))
            {
               lines.push(LocalizationData.getName("scope_slot") + ": " + LocalizationData.getName("default_scope"));
            }
            // the second sight with its side: "Second sight: <optic> (Left)"
            module = UpgradeWindow.attachedIn(item,CosmeticSlot.SECOND_SIGHT);
            if(Boolean(module))
            {
               lines.push(LocalizationData.getName("st_srp_second_sight") + ": " + module.name + " (" + LocalizationData.getName(SightPlace.labelKey(UpgradeWindow.secondSightSide(item))) + ")");
            }
            module = UpgradeWindow.attachedIn(item,CosmeticSlot.MUZZLE);
            if(Boolean(module))
            {
               lines.push(LocalizationData.getName("st_srp_muzzle_slot") + ": " + module.name);
            }
            module = UpgradeWindow.attachedIn(item,CosmeticSlot.GRIP);
            if(Boolean(module))
            {
               lines.push(LocalizationData.getName("st_srp_grip_slot") + ": " + module.name);
            }
            return lines.length > 0 ? lines.join("\n") : null;
         }
         // an item's own camouflage says its weapons or armour piece, as an attachment does (its
         // description is the camouflages' common one, of vests and trousers)
         var ownCamouflage:Boolean = item.category == ItemCategory.CAMOUFLAGES && UpgradeWindow.isOwnCamouflage(int(item.dictId));
         if(item.category != ItemCategory.SCOPES && !ownCamouflage)
         {
            return null;
         }
         // an attachment's stats are its bonus lines (sortModifiers), not its description's words
         if(!ownCamouflage && Boolean(item.itemDescription) && _attachmentStats.length == 0)
         {
            hint = item.itemDescription;
         }
         weaponIds = UpgradeWindow.weaponsFor(item.dictId);
         names = new Array();
         // the chosen kit's weapons (slot 1 or 2) in gold (owner 2026-10-22: "it should in gold
         // highlight your weapon, if it is in the list"; weapon_scopes.md)
         var kit:Array = UpgradeWindow.kitWeapons();
         var owned:Object = new Object();
         i = 0;
         while(i < weaponIds.length)
         {
            weaponDescription = ItemDescriptor.getItemDescriptor("InventoryItems").getItemDescription(weaponIds[i]);
            weaponName = Boolean(weaponDescription) ? weaponDescription.name : null;
            if(Boolean(weaponName) && names.indexOf(weaponName) == -1)
            {
               names.push(weaponName);
            }
            if(Boolean(weaponName) && kit.indexOf(weaponIds[i]) != -1)
            {
               owned[weaponName] = true;
            }
            i = ++i;
         }
         i = 0;
         while(i < names.length)
         {
            if(owned[names[i]])
            {
               names[i] = Util.styledChar(names[i],"gold");
            }
            i = ++i;
         }
         // not while the window is open for a weapon: what it lists fits that weapon (the owner, 2026-11-22)
         var inWindow:Boolean = Boolean(UpgradeWindow.instance) && UpgradeWindow.instance.visible && UpgradeWindow.hostDictId >= 0;
         if(names.length > 0 && (!inWindow || ownCamouflage))
         {
            hint += (hint.length > 0 ? "\n" : "") + LocalizationData.getName("can_be_installed_on") + ": " + names.join(", ");
         }
         if(Boolean(item.itemId) && Boolean(UpgradeWindow.instance) && item.descriptor != ItemPlace.SHOP && !inWindow)
         {
            names = UpgradeWindow.wearers(item);
            if(Boolean(names) && names.length > 0)
            {
               hint += (hint.length > 0 ? "\n" : "") + LocalizationData.getName("installed_on") + ": " + names.join(", ");
            }
         }
         // what a fitted thing of the window's weapon does to it there: keeps it out, or (in a slot) on
         var blocked:String = UpgradeWindow.cardBlock(item);
         if(blocked != null)
         {
            hint += (hint.length > 0 ? "\n" : "") + Util.styledChar(blocked,"red");
         }
         return hint.length > 0 ? hint : null;
      }
      
      public function set data(value:Object) : void
      {
         var nameColor:uint = 0;
         var iconFrame:uint = 0;
         this._data = value;
         var item:ItemData = this._data as ItemData;
         _details = ItemDetailsView.read(item);
         updateDetailsText();
         if(!item)
         {
            this.showReticles(null);
            return;
         }
         trace(this.itemName,this.itemAmmoName,this.textFieldDescription,this.topBlackContainer);
         trace("updateIIR::0",item);
         if(Boolean(this._data.rank))
         {
            if(this._data.rank == ItemRank.ONE)
            {
               nameColor = Colors.RANK_1;
            }
            else if(this._data.rank == ItemRank.TWO)
            {
               nameColor = Colors.RANK_2;
            }
            else
            {
               nameColor = Colors.RANK_3;
            }
         }
         else
         {
            nameColor = Colors.LIGHT_GRAY;
         }
         this.itemName.textField.textColor = nameColor;
         this.itemName.fittedText = item.name;
         this.sellerIcon = Boolean(item.sellerIcon) ? (item.sellerIcon as Icon).clone() : null;
         this.orangeOverlay.visible = false;
         this.itemName.x = this.itemAmmoName.x = Boolean(item.sellerIcon) ? 30 : 10;
         if(Boolean(item.itemDescription && (item.category == ItemCategory.MEDKITS || item.superCategory == SuperCategory.UPGRADES || item.category == ItemCategory.BUNDLE) && item.category != ItemCategory.GENERIC_MONEY) && item.category != ItemCategory.PREMIUM_MONEY)
         {
            this.textFieldDescription.y = item.isStack && item.descriptor < ItemPlace.INVENTORY ? 52 : 32;
            this.textFieldDescription.x = 11;
            this.textFieldDescription.width = 234;
            this.textFieldDescription.styleSheet = MainScene.textStyleSheet;
            this.textFieldDescription.text = item.itemDescription + (item.descriptor == ItemPlace.BUNDLE ? "\n\n" + LocalizationData.getName("bundle_clik_hint") : "");
            this.textFieldDescription.autoSize = TextFieldAutoSize.LEFT;
            this.textFieldDescription.visible = true;
         }
         else
         {
            this.textFieldDescription.visible = false;
         }
         if(item.isWeapon)
         {
            this.itemAmmoName.visible = true;
            trace("isWeapon::",item.ammoText);
            this.itemAmmoName.text = item.ammoText;
         }
         else
         {
            this.itemAmmoName.visible = false;
         }
         _attachmentStats = item.isWeapon ? [] : UpgradeWindow.attachmentStats(int(item.dictId));
         var scopeText:String = this.scopeHintText(item);
         if(!Boolean(scopeText) && _attachmentStats.length > 0)
         {
            this.textFieldDescription.visible = false;
         }
         if(Boolean(scopeText))
         {
            this.textFieldDescription.y = item.isWeapon ? 52 : 32;
            this.textFieldDescription.x = 11;
            this.textFieldDescription.width = 234;
            this.textFieldDescription.styleSheet = MainScene.textStyleSheet;
            this.textFieldDescription.text = scopeText;
            this.textFieldDescription.autoSize = TextFieldAutoSize.LEFT;
            this.textFieldDescription.visible = true;
         }
         this.showReticles(item);
         this.textFieldItemLevel.text = item.equipmentLevel > 0 ? LocalizationData.getName("clan_players_level_label") + " " + String(item.equipmentLevel) : "";
         trace("INFOCAT::",item.isStack,item.descriptor);
         if(item.isWeapon || item.superCategory == SuperCategory.ITEMS)
         {
            iconFrame = item.iconId + (item.isWeapon ? 1 : 100);
            trace("a",item.iconId,iconFrame);
            this.textFieldItemLevel.visible = true;
         }
         else if(item.superCategory == SuperCategory.EQUIPMENT)
         {
            trace("b",item.category);
            this.textFieldItemLevel.visible = true;
         }
         // By its category: the kit's ammo list's rounds have no superCategory.
         else if(ItemFactory.getCategory(item.category) == SuperCategory.AMMO)
         {
            this.textFieldItemLevel.visible = true;
         }
         else
         {
            trace("c");
            this.textFieldItemLevel.visible = false;
         }
         this.layoutHeader(this.naturalHeaderHeight());
         this.itemCompare.setPrimaryWeapon(item);
         trace("updateIIR::2",this._data.name,this._data.modifiers);
         this.fillModifiers();
         this.layoutDetails();
         trace("ItemHint::",item.name,item.descriptor);
         if(item.descriptor == ItemPlace.SHOP)
         {
            this.textFieldStatus.text = LocalizationData.getName("item_hint_label_shop");
         }
         else if(item.descriptor < ItemPlace.INVENTORY)
         {
            this.textFieldStatus.text = LocalizationData.getName("equipped");
         }
         else
         {
            this.textFieldStatus.text = LocalizationData.getName("item_hint_label");
         }

      }

      // The card's bonus and built-in lines, as the card's mode shows them (sortModifiers).
      private function fillModifiers() : void
      {
         var regularModifiers:Array = [];
         var defaultModifiers:Array = [];
         this.sortModifiers(regularModifiers,defaultModifiers);
         this.modifiersList.dataProvider = new DataProvider(regularModifiers);
         this.modifiersList.validateNow();
         this.defaultModifiersList.dataProvider = new DataProvider(defaultModifiers);
         this.defaultModifiersList.validateNow();
      }

      private function naturalHeaderHeight() : Number
      {
         if(getChildByName("reticleBadge") && !textFieldDescription.visible) return 60;
         return textFieldDescription.visible && _attachmentStats.length == 0 ? textFieldDescription.y + textFieldDescription.height : (itemAmmoName.visible ? 55 : 37);
      }

      private function layoutHeader(headerHeight:Number) : void
      {
         topBlackContainer.height = headerHeight;
         propsTopLine.visible = false;
         propsTopLine.y = topBlackContainer.y + topBlackContainer.height;
         itemCompare.y = propsTopLine.y + 10;
      }

      // Descriptions can wrap. Reserve the taller natural header on both cards
      // so every comparison row starts at the same height.
      public function alignComparisonHeader(peer:ItemInfoRenderer) : void
      {
         var ownHeight:Number = naturalHeaderHeight();
         var peerHeight:Number = peer == null ? 0 : peer.naturalHeaderHeight();
         if(peer != null && _data != null && peer._data != null)
            ownHeight = peerHeight = Math.max(ownHeight,peerHeight);
         layoutHeader(ownHeight);
         layoutDetails();
         if(peer != null)
         {
            peer.layoutHeader(peerHeight);
            peer.layoutDetails();
         }
      }

      // The comparison can add/remove rows after the item has been assigned.
      // One layout owner sizes the card and every section for either callback.
      private function layoutDetails(e:Event = null) : void
      {
         // Native timeline children can dispatch RESIZE before this card has
         // data/providers. The final data setter lays it out once all exist.
         if(_data == null || modifiersList.dataProvider == null || defaultModifiersList.dataProvider == null) return;
         if(modifiersList.container == null || defaultModifiersList.container == null) return;
         if(e != null) updateDetailsText();
         var regularHeight:uint = this.modifiersList.container.height * this.modifiersList.scaleY;
         var defaultHeight:uint = this.defaultModifiersList.container.height * this.defaultModifiersList.scaleY;
         var hasDefaultModifiers:Boolean = this.defaultModifiersList.dataProvider.length > 0;
         var hasModifiers:Boolean = Boolean(regularHeight) || Boolean(defaultHeight);
         trace("IIR::FRED",this.itemCompare,this.defaultModfiersBack,this.propsBottomLine,this.bottomBackContainer,this.bottomLine,this.background);
         this.defaultModfiersBack.height = defaultHeight + 11;
         this.propsBottomLine.y = Math.max(this.itemCompare.y + this.itemCompare.height + (this.itemCompare.height > 5 ? 5 : -15),this.propsTopLine.y);
         if(_detailsText != null && _detailsText.visible)
         {
            // Without bars above them (a round's card) the rows start clear of the title band.
            _detailsText.y = this.propsBottomLine.y + (this.itemCompare.height > 5 ? 2 : 8);
            this.propsBottomLine.y = _detailsText.y + _detailsText.height + 6;
         }
         this.bottomBackContainer.y = this.propsBottomLine.y;
         this.bottomBackContainer.height = regularHeight + defaultHeight + (hasModifiers ? 14 : 0) + (Boolean(regularHeight) ? 5 : 0);
         this.bottomLine.y = this.bottomBackContainer.y + this.bottomBackContainer.height;
         this.bottomLine.visible = false;
         this.background.height = this.bottomLine.y + 5;
         if(_attachmentStats.length > 0 && this.textFieldDescription.visible)
         {
            // the guns it fits under its lines, past the card's own line
            this.bottomLine.visible = true;
            this.textFieldDescription.y = this.bottomLine.y + 6;
            this.background.height = this.textFieldDescription.y + this.textFieldDescription.height + 6;
         }
         this.defaultModfiersBack.visible = this.defaultModifiersList.visible = hasDefaultModifiers;
         this.defaultModifiersList.y = this.propsBottomLine.y + 10;
         this.defaultModfiersBack.y = this.propsBottomLine.y + 2;
         this.modifiersList.y = this.defaultModifiersList.y + defaultHeight + (hasDefaultModifiers ? 5 : 0);
         if(this._displayOrange)
         {
            this.orangeOverlay.y = this.propsTopLine.y;
            this.orangeOverlay.height = this.propsBottomLine.y - this.orangeOverlay.y;
         }
      }

      public function get data() : Object
      {
         return this._data;
      }
   }
}

