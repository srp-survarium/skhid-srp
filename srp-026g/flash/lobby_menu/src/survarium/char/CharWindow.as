package survarium.char
{
   import flash.display.Bitmap;
   import flash.display.DisplayObject;
   import flash.display.Graphics;
   import flash.display.MovieClip;
   import flash.display.Shape;
   import flash.display.Sprite;
   import flash.events.Event;
   import flash.events.MouseEvent;
   import flash.external.ExternalInterface;
   import flash.geom.Rectangle;
   import flash.text.TextField;
   import flash.text.TextFieldAutoSize;
   import flash.text.TextFormat;
   import flash.utils.Dictionary;
   import flash.utils.getDefinitionByName;
   import scaleform.clik.controls.Button;
   import scaleform.clik.controls.ButtonBar;
   import scaleform.clik.controls.StatusIndicator;
   import scaleform.clik.controls.TileListSmoothR;
   import scaleform.clik.data.DataProvider;
   import scaleform.clik.events.ButtonEvent;
   import scaleform.clik.events.IndexEvent;
   import scaleform.gfx.MouseEventEx;
   import survarium.Util;
   import survarium.constants.Events;
   import survarium.constants.MoneyType;
   import survarium.controls.Transient;
   import survarium.controls.UIWindow;
   import survarium.data.LocalizationData;
   import survarium.data.PropertiesDescriptor;
   import survarium.interfaces.ISkillRenderer;
   import survarium.player.ReasonsTip;
   import survarium.constants.PropertyDirection;
   import survarium.rooms.RoomsLook;
   import tab_panel.png;
   
   public class CharWindow extends UIWindow
   {
      
      protected const SKILL_LEVELS:uint = 25;
      
      protected const POINTS_PER_LEVEL:uint = 5;
      
      protected var _data:Object;
      
      protected var _enterName:MovieClip;
      
      protected var _treesData:Array = new Array();
      
      protected var _branches:Vector.<*> = new Vector.<*>();
      
      protected var _branchesDict:Dictionary = new Dictionary();
      
      protected var _perkItems:Array = [];
      
      protected var _charStats:DataProvider;
      
      protected var _startStats:Array = [];
      
      protected var _skillContainer:Sprite = new Sprite();
      
      protected var _skillRenderers:Array = new Array();
      
      protected var _skillClassRenderer:Class;
      
      public var points_aviable:int = 0;
      
      public var progressIndicator:StatusIndicator;
      
      public var level_progress_bar:MovieClip;
      
      public var backgrond:MovieClip;
      
      public var _left:MovieClip;
      
      public var _rith:MovieClip;
      
      public var btn_set:Button;
      
      public var btn_reroll:Button;
      
      public var btn_cancel:Button;
      
      public var avatarList:MovieClip;
      
      public var titulList:MovieClip;
      
      public var btn_change_name:Button;
      
      public var btn_change_titul:Button;
      
      public var skillsTabPage:ButtonBar;
      
      public var all_factions:Button;
      
      public var _klan:TextField;
      
      public var _rpvp:TextField;
      
      public var _rpve:TextField;
      
      public var _max_xp:TextField;
      
      public var _week_pvp:TextField;
      
      public var _week_pve:TextField;
      
      public var _week_xp:TextField;
      
      public var _last_achiv:TextField;
      
      public var _total_achiv:TextField;
      
      public var point_available:TextField;
      
      public var point_available_value:TextField;
      
      public var label:TextField;
      
      private var _skillsPropDict:Dictionary = new Dictionary();
      
      private var _skillsArray:Array = [];
      
      private var _skillsProgressArray:Array = [];
      
      public var selectedTabGlow:MovieClip;
      
      private var _activeSkillBranch:int = -1;
      
      private var _skillList:Array;
      
      protected var _propsDescriptor:PropertiesDescriptor;
      
      private var newSkills:Array = [];

      // The tree as the exe gave it to the own window (fill_skills_properties, fill_skills_progress),
      // for another player's (othersWindow); null before it has.
      private static var _treeProps:Array = null;

      private static var _treeProgress:Array = null;

      // Another player's skills window (othersWindow): set once, before init; nothing spends, takes
      // back, resets or confirms, and the points shown are those spent.
      private var _others:Boolean = false;

      // A refused take-back's red locks: the skill right-clicked and the skills of rows it holds,
      // shown until the pointer leaves that skill; null while none is shown.
      private var _refusal:Object = null;

      // The skill builds' row (skill-loadouts.md): five buttons of the branch tabs' own kind
      // (SkillBranchTabCh, its states and its glow), on their grid, each showing the icon that names
      // its build (the player's pick, else its most-ranked skill's) and its number in the corner; its
      // points in the tip. The active loadout's build is the selected one. A click shows that build at
      // once (SkillBuilds, the presets list's ranks) and asks srp; its answer settles it. A right
      // click, or a click on the selected one, opens the picker of the tree's icons. The row takes the
      // branch tabs' place under the title, on their pane; the tabs and their glow move under the
      // points to spend, right above the tree they switch (the owner, 2026-12-07: "builds and skill
      // tree line should be swapped"), on a pane of their own (the window's art, tab_panel.png: a dark
      // plate with its border), as the window places it under them: 7 px left of the buttons, 4 px
      // above. The tree and the column beside it make room for the row.
      private static const TABS_ROW_Y:Number = 140;

      private static const PANE_X:Number = -7;

      private static const PANE_Y:Number = -4;

      private static const ROW_GAP:Number = 6;

      // An icon's height in a build's button, and in the picker's cells.
      private static const BUILD_ICON:Number = 42;

      private static const PICK_CELL:Number = 42;

      private static const PICK_PAD:Number = 10;

      // A skill renderer's art: above its origin, and its height (the tree's rows are drawn from it).
      private static const RENDERER_TOP:Number = 12;

      private static const RENDERER_H:Number = 128;

      public var buildBar:Sprite;

      private var _buildButtons:Array = [];

      // Each button's icon and number, over it.
      private var _buildFaces:Array = [];

      private var _buildGlow:MovieClip;

      private var _treeY:Number = 180;

      private var _stepV:Number = 135;

      // The icon picker open for a build: {view, build}; null while none is.
      private var _picker:Object = null;

      // In `apply_skills` a rank bought with an armour set's skill points is the id SET_RANK_IDS +
      // skill (set-skill-points.md; srp's `set_skill_points::REQUEST_ID_OFFSET`): the exe copies the
      // ids as they are.
      private static const SET_RANK_IDS:int = 1000;

      // The open tree's set skill points (set-skill-points.md), a second counter of the points bar,
      // in its own type (the owner, 2026-12-20, on the first, a caption in its corner: "it can be more
      // beatufiul here , not it is straped on top"): "10 Points available | 3 / 5 Set points", the bar's
      // centre between them, the set's number in its green, which kits give them in its tip. A tree no
      // kit of the active loadout has a set of: the bar as stock.
      private var _setValue:TextField;
      private var _setLabel:TextField;
      private var _setRule:Shape;
      private var _setTip:ReasonsTip;

      // The stock counter's fields' places, which the bar keeps without set points.
      private var _stockValueX:Number;
      private var _stockLabelX:Number;

      // From the bar's centre to each counter.
      private static const SET_SPACE:Number = 18;

      // The bar's ornaments at its ends, which no counter reaches.
      private static const BAR_ORNAMENT:Number = 40;

      public function CharWindow()
      {
         super();
         addEventListener(Event.RENDER,this.init);
         trace("CharWindow::",btnClose,btnClose2,this.btn_set);
      }
      
      override public function get height() : Number
      {
         return 902;
      }
      
      override public function get width() : Number
      {
         return 580;
      }
      
      public function registerRenderer(value:Class) : void
      {
         _skillClassRenderer = value;
      }

      // The skills window of another player (player_gear.md), drawn as the own one is: the tree the
      // exe gave the own window, that player's ranks [{id, value}] (PlayerSkills), the points spent
      // where the own window shows those left, no Confirm, Cancel or reset, and no click spends or
      // takes back. null before the exe gave the tree, or for ranks that are not of this tree (a
      // skill it has not, more points than the skill takes): no window rather than a wrong one.
      public static function othersWindow(ranks:Array) : CharWindow
      {
         if(_treeProps == null || ranks == null)
         {
            return null;
         }
         var props:Object = {};
         for each(var prop:Object in _treeProps)
         {
            props[prop.id] = prop;
         }
         var held:Object = {};
         for each(var rank:Object in ranks)
         {
            prop = props[rank.id];
            if(prop == null || rank.value > uint(prop.max_value))
            {
               return null;
            }
            held[rank.id] = uint(rank.value);
         }
         var values:Array = [];
         var spent:uint = 0;
         var branchPoints:Array = [0,0,0,0,0];
         for each(prop in _treeProps)
         {
            var points:uint = uint(held[prop.id]);
            values.push({
               id:prop.id,
               value:points
            });
            spent += points;
            if(prop.branch >= 0 && prop.branch < branchPoints.length)
            {
               branchPoints[prop.branch] += points;
            }
         }
         var progress:Array = [];
         for(var b:int = 0; b < branchPoints.length; b++)
         {
            var branch:Object = {};
            var given:Object = _treeProgress != null ? _treeProgress[b] : null;
            for(var field:String in given)
            {
               branch[field] = given[field];
            }
            branch.points = branchPoints[b];
            progress.push(branch);
         }
         var win:CharWindow = new (getDefinitionByName("SrvCharWindow") as Class)();
         win._others = true;
         win.registerRenderer(getDefinitionByName("SrvSkillRendererCh") as Class);
         win.init(null);
         win.fillSkillsProperties(_treeProps);
         win.fillSkills(values);
         win.setPoints(spent);
         win.fillSkillsProgress(progress);
         return win;
      }
      
      public function init(e:Event) : void
      {
         removeEventListener(Event.RENDER,this.init);
         trace("CWinit",this.btn_reroll,this.btn_set,this.btn_reroll,this.btn_cancel,this.skillsTabPage);
         this.btn_reroll.enabled = true;
         this.btn_set.visible = this.btn_cancel.visible = this.btn_reroll.visible = !this._others;
         LocalizationData.addTextField(this.point_available,this._others ? "st_srp_points_spent" : "points_aviable");
         LocalizationData.addTextField(this.label,"abilities");
         LocalizationData.addCallback(this.onLocal,"reroll");
         this.btn_reroll.tooltipRendererName = "SrvProfileTipRenderer";
         this.btn_set.addEventListener(ButtonEvent.CLICK,this.saveChanges);
         this.btn_reroll.addEventListener(ButtonEvent.CLICK,this.rerollChanges);
         this.btn_cancel.addEventListener(ButtonEvent.CLICK,this.cancelChanges);
         if(this._rith)
         {
            this._rith.addEventListener(ButtonEvent.CLICK,this.scrollAchiv);
         }
         if(this._left)
         {
            this._left.addEventListener(ButtonEvent.CLICK,this.scrollAchiv);
         }
         if(this.avatarList)
         {
            this.avatarList.btn_set.addEventListener(MouseEvent.CLICK,this.setNewAvatar);
            this.avatarList.btn_cancel.addEventListener(MouseEvent.CLICK,this.hideAvatars);
            this.avatarList.visible = false;
         }
         if(this.titulList)
         {
            this.titulList.visible = false;
            this.titulList.btn_set.addEventListener(MouseEvent.CLICK,this.setNewTitul);
            this.titulList.btn_cancel.addEventListener(MouseEvent.CLICK,this.hideTituls);
         }
         this.skillsTabPage.addEventListener(IndexEvent.INDEX_CHANGE,this.updateSkillsData);
         this._skillContainer.addEventListener(Events.SKILL_UPDATE,this.onSkillUpdate);
         this._skillContainer.addEventListener(Events.SKILL_TAKE_BACK,this.onSkillTakeBack);
         this._skillContainer.addEventListener(Events.SHOW_ANTISKILLS,this.onSkillAntiskills);
         this._skillContainer.addEventListener(Events.HIDE_ANTISKILLS,this.onSkillHideAntiskills);
         if(this.btn_change_titul)
         {
            this.btn_change_titul.addEventListener(MouseEvent.CLICK,this.showTitulList);
         }
         this.skillsTabPage.dataProvider = new DataProvider([{
            name:"skills_01",
            id:0,
            index:0,
            icon:1
         },{
            name:"skills_02",
            id:1,
            index:1,
            icon:2
         },{
            name:"skills_03",
            id:2,
            index:2,
            icon:3
         },{
            name:"skills_04",
            id:3,
            index:3,
            icon:4
         },{
            name:"skills_05",
            id:4,
            index:4,
            icon:5
         }]);
         addChild(this._skillContainer);
         this.makeBuildBar();
      }
      
      private function onLocal(value:String) : void
      {
         this.btn_reroll.data = {name:value};
         this.btn_set.label = LocalizationData.getName("confirm").toUpperCase();
         this.btn_cancel.label = LocalizationData.getName("cancel").toUpperCase();
         this.drawBuildTabs();
         // the counters' words in the new language
         this.drawSetPoints();
      }

      private function makeBuildBar() : void
      {
         // Another player's window has no builds' row (the owner, 2026-12-07: "no need to show skill
         // builds at all when checking other players"): the tree where the stock window has it, and
         // the own builds (SkillBuilds, the viewer's) neither read nor listened to.
         if(this._others)
         {
            return;
         }
         var Tab:Class = getDefinitionByName("SkillBranchTabCh") as Class;
         var w:Number = this.skillsTabPage.buttonWidth;
         this.buildBar = new Sprite();
         this.buildBar.x = this.skillsTabPage.x;
         this.buildBar.y = this.skillsTabPage.y;
         this.selectedTabGlow.y += TABS_ROW_Y - this.skillsTabPage.y;
         this.skillsTabPage.y = TABS_ROW_Y;
         var pane:Bitmap = new Bitmap(new tab_panel.png());
         pane.name = "tabsPane";
         pane.x = this.skillsTabPage.x + PANE_X;
         pane.y = TABS_ROW_Y + PANE_Y;
         addChildAt(pane,getChildIndex(this.skillsTabPage));
         for(var i:int = 0; i < SkillBuilds.COUNT; i++)
         {
            var button:Button = new Tab() as Button;
            button.name = String(i);
            button.x = i * w;
            button.width = w;
            button.data = {
               "name":"",
               "icon":1
            };
            button.addEventListener(MouseEvent.CLICK,this.onBuildClick);
            this.buildBar.addChild(button);
            this._buildButtons.push(button);
         }
         // Over the buttons, not in them: a button is stretched to its width, its children with it.
         for(i = 0; i < SkillBuilds.COUNT; i++)
         {
            var face:Sprite = new Sprite();
            face.name = "buildFace" + i;
            face.x = i * w;
            face.mouseEnabled = false;
            face.mouseChildren = false;
            this.buildBar.addChild(face);
            this._buildFaces.push(face);
         }
         addChild(this.buildBar);
         var Glow:Class = getDefinitionByName("SelectedTabGlow") as Class;
         this._buildGlow = new Glow() as MovieClip;
         this._buildGlow.mouseEnabled = false;
         this._buildGlow.mouseChildren = false;
         addChild(this._buildGlow);
         this.makeSetCounter();
         this.makeRoomForBuilds(TABS_ROW_Y + this.skillsTabPage.height + ROW_GAP);
         SkillBuilds.changed = this.onBuildsChanged;
         this.drawBuildTabs();
      }

      // What sits under the branch tabs from `top` down: the tree's rows (their step made to fit above the
      // buttons' band) and the column on the right (the reset button, the branch's progress and its
      // track: moved down, the track as long as from there to where it ended).
      private function makeRoomForBuilds(top:Number) : void
      {
         var floor:Number = this.btn_set.getBounds(this).y - ROW_GAP;
         this._treeY = top + RENDERER_TOP;
         this._stepV = Math.min(135,Math.floor((floor - top - RENDERER_H) / 4));
         this.btn_reroll.y += top - this.btn_reroll.getBounds(this).y;
         for(var i:int = 0; i < numChildren; i++)
         {
            var child:DisplayObject = getChildAt(i);
            var at:Rectangle = child.getBounds(this);
            // the progress and its track: the tall pieces at the window's right edge
            if(at.x > this.btn_reroll.getBounds(this).right && at.height > (floor - top) / 2)
            {
               child.scaleY *= (at.bottom - top) / at.height;
               child.y += top - child.getBounds(this).y;
            }
         }
      }

      private function buildText(size:int, color:uint) : TextField
      {
         var format:TextFormat = this.point_available.getTextFormat();
         var field:TextField = new TextField();
         field.defaultTextFormat = new TextFormat(format.font,size,color,format.bold);
         field.embedFonts = this.point_available.embedFonts;
         field.selectable = false;
         field.mouseEnabled = false;
         field.multiline = false;
         field.wordWrap = false;
         field.autoSize = TextFieldAutoSize.LEFT;
         return field;
      }

      // The buttons as the builds now are: each one's icon and number, the shown one selected with
      // the branch tabs' glow, the tips.
      private function drawBuildTabs() : void
      {
         if(this.buildBar == null || this._others)
         {
            return;
         }
         var shown:int = SkillBuilds.shown();
         var w:Number = this.skillsTabPage.buttonWidth;
         var h:Number = this.skillsTabPage.height;
         for(var i:int = 0; i < this._buildButtons.length; i++)
         {
            var button:Button = this._buildButtons[i];
            button.enabled = SkillBuilds.known;
            button.selected = SkillBuilds.known && i == shown;
            // the branch's icon of the tab's own art gives way to the build's
            if(button.hasOwnProperty("icon") && button["icon"] != null)
            {
               button["icon"].visible = false;
            }
            var face:Sprite = this._buildFaces[i];
            while(face.numChildren > 0)
            {
               face.removeChildAt(0);
            }
            var lit:Boolean = button.selected;
            var icon:DisplayObject = SkillBuilds.buildIcon(i,BUILD_ICON);
            var number:TextField;
            if(icon != null)
            {
               icon.x = w / 2;
               icon.y = h / 2;
               icon.alpha = lit ? 1 : 0.7;
               face.addChild(icon);
               number = this.buildText(14,lit ? 16777215 : RoomsLook.GREY);
               number.text = String(i + 1);
               number.x = 8;
               number.y = 4;
            }
            else
            {
               number = this.buildText(22,lit ? 16777215 : RoomsLook.GREY);
               number.text = String(i + 1);
               number.x = Math.round((w - number.width) / 2);
               number.y = Math.round((h - number.height) / 2);
            }
            face.addChild(number);
            var spent:int = SkillBuilds.spent(i);
            button.data.name = LocalizationData.getName("st_srp_skill_build_tip").split("%1$s").join(String(i + 1)).split("%2$s").join(String(spent));
         }
         var at:Button = this._buildButtons[shown];
         this._buildGlow.visible = SkillBuilds.known;
         this._buildGlow.width = 214;
         this._buildGlow.x = this.buildBar.x + at.x - 50;
         this._buildGlow.y = this.buildBar.y - (this.skillsTabPage.y - this.selectedTabGlow.y);
      }

      // A build's button: a left click chooses it, or opens its icons on the build shown; a right
      // click opens its icons.
      private function onBuildClick(e:MouseEvent) : void
      {
         var build:int = int(DisplayObject(e.currentTarget).name);
         var ex:MouseEventEx = e as MouseEventEx;
         var right:Boolean = ex != null && ex.buttonIdx == MouseEventEx.RIGHT_BUTTON;
         if(!SkillBuilds.known)
         {
            return;
         }
         if(right || build == SkillBuilds.shown())
         {
            this.openPicker(build);
            return;
         }
         this.chooseBuild(build);
      }

      // The tree's icons, a row a branch, under the builds' row: a click names the build by it (the
      // pick again: none, its most-ranked skill's). A transient (Transient): a press outside or Esc
      // closes it.
      public function openPicker(build:int) : void
      {
         this.closePicker();
         if(this._others)
         {
            return;
         }
         var rows:Array = [];
         for(var id:String in this._skillsPropDict)
         {
            var prop:Object = this._skillsPropDict[id];
            var branch:int = prop.branch == undefined ? int(int(id) / 100) - 1 : int(prop.branch);
            if(branch < 0)
            {
               continue;
            }
            while(rows.length <= branch)
            {
               rows.push([]);
            }
            rows[branch].push(int(id));
         }
         var view:Sprite = new Sprite();
         // As many to a line as the builds' row is wide; a branch starts a line, a long one wraps.
         var columns:int = Math.floor((SkillBuilds.COUNT * this.skillsTabPage.buttonWidth - 2 * PICK_PAD) / PICK_CELL);
         var widest:int = 0;
         var r:int;
         for(r = 0; r < rows.length; r++)
         {
            rows[r].sort(this.treeOrder);
            widest = Math.max(widest,Math.min(columns,rows[r].length));
         }
         var picked:int = SkillBuilds.icon(build);
         var used:int = 0;
         var c:int;
         for(r = 0; r < rows.length; r++)
         {
            if(rows[r].length == 0)
            {
               continue;
            }
            c = 0;
            for each(var skill:int in rows[r])
            {
               if(c == columns)
               {
                  c = 0;
                  used++;
               }
               var icon:DisplayObject = SkillBuilds.skillIcon(skill,BUILD_ICON - 6);
               if(icon == null)
               {
                  continue;
               }
               var cell:Sprite = new Sprite();
               cell.name = String(skill);
               cell.buttonMode = true;
               cell.mouseChildren = false;
               cell.x = PICK_PAD + c * PICK_CELL;
               cell.y = PICK_PAD + used * PICK_CELL;
               icon.x = icon.y = PICK_CELL / 2;
               cell.addChild(icon);
               this.drawPickCell(cell,skill == picked,false);
               cell.addEventListener(MouseEvent.ROLL_OVER,this.onPickOver);
               cell.addEventListener(MouseEvent.ROLL_OUT,this.onPickOut);
               cell.addEventListener(MouseEvent.CLICK,this.onPick);
               view.addChild(cell);
               c++;
            }
            used++;
         }
         var g:Graphics = view.graphics;
         var vw:Number = PICK_PAD * 2 + widest * PICK_CELL;
         var vh:Number = PICK_PAD * 2 + used * PICK_CELL;
         g.beginFill(2039840,0.6);
         g.drawRect(0,0,vw,vh);
         g.endFill();
         g.beginFill(197636,0.97);
         g.drawRect(1,1,vw - 2,vh - 2);
         g.endFill();
         var button:Button = this._buildButtons[build];
         view.x = Math.max(this.buildBar.x,Math.min(this.buildBar.x + button.x,this.buildBar.x + this.buildBar.width - vw));
         view.y = this.buildBar.y + this.skillsTabPage.height + 2;
         addChild(view);
         this._picker = {
            "view":view,
            "build":build
         };
         Transient.open(view,button,this.closePicker);
      }

      // Two skills of a branch as the tree reads (fillSkillsList places them so): row I's left to
      // right, then row II's, and so on; the lower id of two in one place.
      private function treeOrder(a:int, b:int) : int
      {
         var pa:Object = this._skillsPropDict[a];
         var pb:Object = this._skillsPropDict[b];
         var by:int = int(pa.row) - int(pb.row);
         if(by == 0)
         {
            by = int(pa.column) - int(pb.column);
         }
         return by != 0 ? by : a - b;
      }

      private function drawPickCell(cell:Sprite, chosen:Boolean, over:Boolean) : void
      {
         var g:Graphics = cell.graphics;
         g.clear();
         // Alpha 0 is not hit-tested in Scaleform: 0.01.
         g.beginFill(16777215,over ? 0.08 : 0.01);
         g.drawRect(0,0,PICK_CELL,PICK_CELL);
         g.endFill();
         if(chosen)
         {
            g.beginFill(RoomsLook.GOLD,1);
            g.drawRect(0,0,PICK_CELL,1);
            g.drawRect(0,PICK_CELL - 1,PICK_CELL,1);
            g.drawRect(0,1,1,PICK_CELL - 2);
            g.drawRect(PICK_CELL - 1,1,1,PICK_CELL - 2);
            g.endFill();
         }
      }

      private function onPickOver(e:MouseEvent) : void
      {
         var cell:Sprite = e.currentTarget as Sprite;
         this.drawPickCell(cell,this._picker != null && int(cell.name) == SkillBuilds.icon(int(this._picker.build)),true);
      }

      private function onPickOut(e:MouseEvent) : void
      {
         var cell:Sprite = e.currentTarget as Sprite;
         this.drawPickCell(cell,this._picker != null && int(cell.name) == SkillBuilds.icon(int(this._picker.build)),false);
      }

      private function onPick(e:MouseEvent) : void
      {
         if(this._picker == null)
         {
            return;
         }
         var build:int = int(this._picker.build);
         var skill:int = int(DisplayObject(e.currentTarget).name);
         this.closePicker();
         SkillBuilds.pickIcon(build,skill == SkillBuilds.icon(build) ? 0 : skill);
         this.drawBuildTabs();
      }

      // The picker open; null while none is (the harness's).
      public function get pickerView() : Sprite
      {
         return this._picker != null ? this._picker.view : null;
      }

      public function closePicker() : void
      {
         if(this._picker == null)
         {
            return;
         }
         var view:Sprite = this._picker.view;
         this._picker = null;
         Transient.closed(view);
         if(view.parent != null)
         {
            view.parent.removeChild(view);
         }
      }

      // A build tab: the points not confirmed are dropped (Cancel's work), the build is drawn at
      // once from the list's ranks and asked of srp (SkillBuilds.choose).
      public function chooseBuild(build:int) : void
      {
         if(this._others || !SkillBuilds.known || build == SkillBuilds.shown())
         {
            return;
         }
         if(this.btn_cancel.enabled)
         {
            this.cancelChanges(null);
         }
         var level:int = this.confirmedLevel();
         if(SkillBuilds.choose(build))
         {
            this.showBuildRanks(build,level);
         }
         this.drawBuildTabs();
      }

      // The level: the exe's points to spend and the confirmed ranks (fill_char_info's
      // points_available is the level less them); -1 before the exe's first skills.
      private function confirmedLevel() : int
      {
         if(this._data == null || this._data.points_available == undefined)
         {
            return -1;
         }
         var level:int = int(this._data.points_available);
         for each(var skillData:Object in this._skillsArray)
         {
            level += int(skillData.value) - int(skillData.setValue);
         }
         return level;
      }

      // The window as the exe draws the server's skills, from a build's ranks in srp's list: each
      // skill's rank, the points to spend, each branch's points (the reset button).
      private function showBuildRanks(build:int, level:int) : void
      {
         var held:Object = SkillBuilds.ranks(build);
         var spent:int = 0;
         var branches:Array = [0,0,0,0,0];
         for each(var skillData:Object in this._skillsArray)
         {
            var prop:Object = this._skillsPropDict[skillData.id];
            var tab:int = prop == null || prop.branch == undefined ? int(skillData.id / 100) - 1 : int(prop.branch);
            spent += int(held[String(skillData.id)]);
            this.takeRanks(skillData,int(held[String(skillData.id)]),this.shownSetRank(build,skillData.id,tab),tab);
            if(tab >= 0 && tab < branches.length)
            {
               branches[tab] += skillData.value;
            }
         }
         for(var i:int = 0; i < this._skillsProgressArray.length; i++)
         {
            if(this._skillsProgressArray[i] != null && i < branches.length)
            {
               this._skillsProgressArray[i].points = branches[i];
            }
         }
         if(level >= 0)
         {
            this._data.points_available = level - spent;
            this.setPoints(level - spent);
         }
         this.fillSkillsList(this._activeSkillBranch);
         this.btn_set.enabled = false;
         this.btn_cancel.enabled = false;
      }

      // srp's list: the tabs again; a refusal or a lost answer draws the active loadout's build. Its
      // set ranks and set skill points follow every kit change (set-skill-points.md): with nothing
      // pending, the build shown is drawn again with them.
      private function onBuildsChanged(redraw:Boolean) : void
      {
         if(this._others)
         {
            return;
         }
         if(redraw)
         {
            if(this.btn_cancel.enabled)
            {
               this.cancelChanges(null);
            }
            this.showBuildRanks(SkillBuilds.shown(),this.confirmedLevel());
         }
         else if(!this.btn_cancel.enabled && this._skillList != null)
         {
            this.showBuildRanks(SkillBuilds.shown(),this.confirmedLevel());
         }
         this.drawBuildTabs();
      }

      // A skill's ranks as the window holds them: `own` the build's, `set` those bought with the set's
      // points; `value` and `newValue` (what the renderers draw and count) their sum, `newOwn` and
      // `newSetValue` what is pending of each.
      private function takeRanks(skillData:Object, own:int, set:int, tab:int) : void
      {
         skillData.setValue = set;
         skillData.newSetValue = set;
         skillData.newOwn = own;
         skillData.value = own + set;
         skillData.newValue = own + set;
         var pool:Object = this._others ? null : SkillBuilds.pool(tab + 1);
         skillData.setTip = pool != null ? LocalizationData.getName(pool.set) + ": " + LocalizationData.getName("st_srp_set_points_tip").split("%s").join(kitsText(pool)) : null;
      }

      // The set rank of skill `id` (of tab `tab`) the window shows for `build`: none for a tree no kit
      // of the active loadout has a set of (the build keeps them).
      private function shownSetRank(build:int, id:int, tab:int) : int
      {
         return !this._others && SkillBuilds.pool(tab + 1) != null ? int(SkillBuilds.setRanks(build)[String(id)]) : 0;
      }

      // The open tab's set skill points ({points, kits, set, icon}); null for none.
      private function openPool() : Object
      {
         return this._others || this._activeSkillBranch < 0 ? null : SkillBuilds.pool(this._activeSkillBranch + 1);
      }

      // The open tab's set points not spent, pending spending counted.
      private function setPointsLeft() : int
      {
         var pool:Object = this.openPool();
         if(pool == null || this._skillList == null)
         {
            return 0;
         }
         var spent:int = 0;
         for each(var skillData:Object in this._skillList[this._activeSkillBranch])
         {
            spent += int(skillData.newSetValue);
         }
         return int(pool.points) - spent;
      }

      // A renderer changed its rank by a point (`newValue`): an own point while there is one, else
      // the set's (the owner, 2026-12-19: "those green points should be spent last always"); taken
      // back, the set's first. `points_aviable` is still the own points before this one.
      private function settlePoint(skillData:Object) : void
      {
         var change:int = int(skillData.newValue) - int(skillData.newOwn) - int(skillData.newSetValue);
         if(change > 0)
         {
            if(this.points_aviable > 0)
            {
               skillData.newOwn = int(skillData.newOwn) + change;
            }
            else
            {
               skillData.newSetValue = int(skillData.newSetValue) + change;
            }
         }
         else if(change < 0)
         {
            var back:int = Math.min(-change,int(skillData.newSetValue));
            skillData.newSetValue = int(skillData.newSetValue) - back;
            skillData.newOwn = int(skillData.newOwn) + change + back;
         }
      }

      // The kits of the active loadout that give a tree's set points, wearing a set of it whole
      // (`pool.kits`, bit k for the k-th of the account's three kits), as the kit tabs are titled:
      // "from Profile 2", or all of them. The points are every kit's (set-skill-points.md).
      private static function kitsText(pool:Object) : String
      {
         var kits:int = int(pool.kits);
         if((kits & 7) == 7)
         {
            return LocalizationData.getName("st_srp_set_points_all_kits");
         }
         var numbers:Array = [];
         for(var k:int = 0; k < 3; k++)
         {
            if(kits & 1 << k)
            {
               numbers.push(String(k + 1));
            }
         }
         return LocalizationData.getName("st_srp_set_points_kits").split("%s").join(numbers.join(", "));
      }

      // The set counter's fields, each a copy of the stock one's type (font, size, filters), its number
      // in the set's green; a rule between the counters; the tip over the set's.
      private function makeSetCounter() : void
      {
         this._stockValueX = this.point_available_value.x;
         this._stockLabelX = this.point_available.x;
         this._setValue = this.counterField(this.point_available_value,"setPointsValue",SkillBuilds.SET_GREEN);
         this._setLabel = this.counterField(this.point_available,"setPointsLabel",uint(this.point_available.getTextFormat().color));
         this._setRule = new Shape();
         this._setRule.name = "setPointsRule";
         this._setRule.visible = false;
         addChild(this._setRule);
         this._setTip = new ReasonsTip();
         this._setTip.name = "setPointsTip";
         this._setTip.focusable = false;
         this._setTip.visible = false;
         addChild(this._setTip);
         this._setTip.validateNow();
         this._setTip.tooltipRendererName = "SrvProfileTipRendererStyled";
      }

      private function counterField(stock:TextField, name:String, color:uint) : TextField
      {
         var format:TextFormat = stock.getTextFormat();
         format.color = color;
         format.align = "left";
         var field:TextField = new TextField();
         field.name = name;
         field.defaultTextFormat = format;
         field.embedFonts = stock.embedFonts;
         field.filters = stock.filters;
         field.selectable = false;
         field.mouseEnabled = false;
         field.multiline = false;
         field.wordWrap = false;
         field.width = stock.width + 200;
         field.height = stock.height;
         field.y = stock.y;
         field.visible = false;
         addChild(field);
         return field;
      }

      // The open tab's set points as the bar's second counter: the own counter left of the bar's
      // centre, the set's right of it, a rule between them, both as wide as their texts in the
      // player's language; past the bar's right ornament, both move left. The kits that give them:
      // the set counter's tip ("Shturm: from Profile 3").
      private function drawSetPoints() : void
      {
         if(this._setValue == null)
         {
            return;
         }
         var pool:Object = this.openPool();
         this.point_available_value.x = this._stockValueX;
         this.point_available.x = this._stockLabelX;
         this._setValue.visible = this._setLabel.visible = this._setRule.visible = this._setTip.visible = pool != null;
         if(pool == null)
         {
            this._setTip.hideNow();
            return;
         }
         this._setValue.text = this.setPointsLeft() + " / " + pool.points;
         this._setLabel.text = LocalizationData.getName("st_srp_set_points");
         // The stock counter draws its number centred in its field and its words from the field's
         // left (2 px in); the set's has their gap.
         var number:TextField = this.point_available_value;
         var words:TextField = this.point_available;
         var gap:Number = this._stockLabelX + 2 - this._stockValueX - (number.width + number.textWidth) / 2;
         var left:Number = this.skillsTabPage.x + BAR_ORNAMENT;
         var right:Number = this.skillsTabPage.x + 5 * this.skillsTabPage.buttonWidth - BAR_ORNAMENT;
         var centre:Number = (left + right) / 2;
         var setWidth:Number = this._setValue.textWidth + gap + this._setLabel.textWidth;
         centre -= Math.max(0,centre + SET_SPACE + setWidth - right);
         words.x = Math.round(centre - SET_SPACE - words.textWidth - 2);
         number.x = words.x - (this._stockLabelX - this._stockValueX);
         this._setValue.x = Math.round(centre + SET_SPACE - 2);
         this._setLabel.x = Math.round(this._setValue.x + this._setValue.textWidth + gap);
         // The rule over the words' line, from their cap height to their baseline.
         var g:Graphics = this._setRule.graphics;
         g.clear();
         g.beginFill(uint(words.getTextFormat().color),0.4);
         g.drawRect(Math.round(centre),Math.round(words.y + words.height * 0.27),1,Math.round(words.height * 0.5));
         g.endFill();
         // The tip's area: the set counter.
         var tip:Graphics = this._setTip.graphics;
         tip.clear();
         tip.beginFill(0,0.01);
         tip.drawRect(0,0,setWidth + 8,number.height);
         tip.endFill();
         this._setTip.x = this._setValue.x - 2;
         this._setTip.y = number.y;
         this._setTip.tipData = {"name":LocalizationData.getName(pool.set) + ": " + kitsText(pool)};
      }
      
      private function onSkillHideAntiskills(e:Event) : void
      {
         var antiskills:Array = e.target.data.antiskills;
         var l:uint = this._skillRenderers.length;
         var l_antiskills:uint = antiskills.length;
         for(var j:uint = 0; j < l_antiskills; j++)
         {
            for(var i:uint = 0; i < l; i++)
            {
               var renderer:MovieClip = this._skillRenderers[i];
               var rendererData:Object = renderer.data;
               if(rendererData.id == antiskills[j])
               {
                  renderer.showLock(false);
               }
            }
         }
      }
      
      private function handleAntiskills() : void
      {
         trace("handleAntiskills");
         var l:uint = this._skillRenderers.length;
         for(var i:uint = 0; i < l; i++)
         {
            var renderer:MovieClip = this._skillRenderers[i];
            var rendererData:Object = renderer.data;
            var antiskills:Array = rendererData.antiskills;
            if(antiskills && renderer.enabled)
            {
               var l_antiskills:uint = antiskills.length;
               for(var j:uint = 0; j < l_antiskills; j++)
               {
                  var rendererToLock:MovieClip = this.getSkillRenderer(antiskills[j]);
                  if(rendererToLock && rendererToLock.enabled)
                  {
                     rendererToLock.lock(Boolean(rendererData.newValue > 0));
                  }
               }
            }
         }
      }
      
      private function getSkillRenderer(id:uint) : MovieClip
      {
         var l:uint = this._skillRenderers.length;
         for(var i:uint = 0; i < l; i++)
         {
            var renderer:MovieClip = this._skillRenderers[i];
            var rendererData:Object = renderer.data;
            if(rendererData.id == id)
            {
               return renderer;
            }
         }
         return null;
      }
      
      private function onSkillAntiskills(e:Event) : void
      {
         var antiskills:Array = e.target.data.antiskills;
         trace("onSkillAntiskills",antiskills);
         var l:uint = this._skillRenderers.length;
         var l_antiskills:uint = antiskills.length;
         for(var j:uint = 0; j < l_antiskills; j++)
         {
            for(var i:uint = 0; i < l; i++)
            {
               var renderer:MovieClip = this._skillRenderers[i];
               var rendererData:Object = renderer.data;
               if(rendererData.id == antiskills[j])
               {
                  renderer.showLock(true);
               }
            }
         }
      }
      
      private function onSkillUpdate(e:Event) : void
      {
         if(this._others)
         {
            return;
         }
         var changed:MovieClip = e.target as MovieClip;
         if(changed != null && changed.data != null)
         {
            this.settlePoint(changed.data);
         }
         this.btn_set.enabled = true;
         this.btn_cancel.enabled = true;
         var branchPoints:int = (this.getBranchPoints());
         var spendPoints:int = (this.getSpendPoints());
         trace("onSkillUpdate",this._data.points_available,spendPoints);
         this.setPoints(this._data.points_available - spendPoints);
         this.setSkillProgress(branchPoints);
         this.handleAntiskills();
         this.checkButton();
      }
      
      // A right click on a skill with points (the owner, 2026-11-27): one point back, confirmed or
      // pending, free and pending until Confirm, unless the skills of a row would keep points their
      // branch no longer reaches; then nothing changes and those skills show their red lock while
      // the pointer stays on the skill (the server's rule: SkillsTree::validate).
      private function onSkillTakeBack(e:Event) : void
      {
         if(this._others)
         {
            return;
         }
         var renderer:MovieClip = e.target as MovieClip;
         var skillData:Object = renderer.data;
         skillData.newValue -= 1;
         var stranded:Array = this.strandedSkills();
         skillData.newValue += 1;
         if(stranded.length > 0)
         {
            this.showRefusal(renderer,stranded);
            return;
         }
         ISkillRenderer(renderer).takeBack();
      }

      // The open branch's skills with points in a row its points no longer reach.
      private function strandedSkills() : Array
      {
         var unlocked:uint = this.getBranchUnlockedLevel().points;
         var stranded:Array = [];
         for each(var renderer:MovieClip in this._skillRenderers)
         {
            var rendererData:Object = renderer.data;
            if(renderer.parent == this._skillContainer && rendererData && rendererData.newValue > 0 && rendererData.branch_points > unlocked)
            {
               stranded.push(renderer);
            }
         }
         return stranded;
      }

      private function showRefusal(renderer:MovieClip, stranded:Array) : void
      {
         this.hideRefusal();
         for each(var held:ISkillRenderer in stranded)
         {
            held.showLock(true);
         }
         _refusal = {
            renderer:renderer,
            stranded:stranded
         };
         renderer.addEventListener(MouseEvent.ROLL_OUT,this.hideRefusal);
      }

      private function hideRefusal(e:Event = null) : void
      {
         if(!this._refusal)
         {
            return;
         }
         this._refusal.renderer.removeEventListener(MouseEvent.ROLL_OUT,this.hideRefusal);
         for each(var held:ISkillRenderer in this._refusal.stranded)
         {
            held.showLock(false);
         }
         _refusal = null;
      }

      private function setSkillProgress(branchPoints:uint) : void
      {
         this.progressIndicator.value = Math.min(this.indicatorPoints(branchPoints) + 1,this.progressIndicator.maximum - this.POINTS_PER_LEVEL);
         var unclockedData:Object = this.getBranchUnlockedLevel();
         var unlocked:uint = unclockedData.points;
         if(unclockedData.lastUnlocked == true)
         {
            this.progressIndicator.value = this.progressIndicator.maximum;
         }
         trace("setSkillProgress::",branchPoints,unlocked,"|",this.points_aviable);
         var l:uint = this._skillRenderers.length;
         for(var i:uint = 0; i < l; i++)
         {
            var renderer:ISkillRenderer = this._skillRenderers[i];
            var rendererData:Object = renderer.data;
            // Rows open by the tree's points, whoever paid; a point to take is an own one or the
            // open tab's set's (set-skill-points.md).
            renderer.enabled = rendererData.branch_points <= unlocked;
            renderer.unlockable = !this._others && (this.points_aviable > 0 || this.setPointsLeft() > 0);
            renderer.invalidateData();
         }
         this.drawSetPoints();
      }
      
      // Where branchPoints fall on the progress indicator, whose rows are POINTS_PER_LEVEL apart:
      // a row's mark is reached at the branch points the tree gives that row, and between two rows
      // the bar moves evenly (stock rows ask 0/5/10/15/20, drawn as the points themselves; the
      // medical tree's 0/3/7/12/17 mark its rows at those points)
      private function indicatorPoints(branchPoints:uint) : Number
      {
         var thresholds:Array = [];
         for each(var skillData:Object in this._skillList[this._activeSkillBranch])
         {
            if(skillData && skillData.branch_points <= this.SKILL_LEVELS)
            {
               thresholds[skillData.level] = skillData.branch_points;
            }
         }
         var rows:Array = [];
         for(var r:int = 0; r < thresholds.length; r++)
         {
            if(thresholds[r] != undefined)
            {
               rows.push(r);
            }
         }
         if(rows.length == 0 || branchPoints < thresholds[rows[0]])
         {
            return branchPoints;
         }
         var k:int = 0;
         while(k + 1 < rows.length && thresholds[rows[k + 1]] <= branchPoints)
         {
            k++;
         }
         var at:Number = this.POINTS_PER_LEVEL * (rows[k] - rows[0]);
         var over:Number = branchPoints - thresholds[rows[k]];
         if(k + 1 == rows.length)
         {
            return at + over;
         }
         return at + this.POINTS_PER_LEVEL * (rows[k + 1] - rows[k]) * over / (thresholds[rows[k + 1]] - thresholds[rows[k]]);
      }
      
      private function getBranchUnlockedLevel() : Object
      {
         var _currentSkills:Array = this._skillList[this._activeSkillBranch];
         _currentSkills.sortOn(["level","id"],Array.NUMERIC);
         var l:uint = _currentSkills.length;
         var data:Object = {};
         var value:uint = 0;
         var points:uint = 0;
         var lastUnlocked:Boolean = false;
         // the branch points of the branch's last tier: 20 in the stock and artefact trees, 17 in the medical
         // (medical-skills.md, artefact-skills.md); the bar fills when it is taken
         var lastTier:uint = 0;
         for each(var tierData:Object in _currentSkills)
         {
            if(tierData && tierData.branch_points <= this.SKILL_LEVELS)
            {
               lastTier = Math.max(lastTier,tierData.branch_points);
            }
         }
         for(var i:uint = 0; i < l; i++)
         {
            var skillData:Object = _currentSkills[i];
            trace("getBranchUnlockedLevel",skillData.id,skillData.branch_points,skillData.newValue);
            if(skillData && skillData.branch_points <= this.SKILL_LEVELS)
            {
               if(skillData.branch_points <= value)
               {
                  // the branch points this row asks, whole (the stock window rounded them down
                  // to fives; the medical tree's second row opens at 3: medical-skills.md)
                  points = skillData.branch_points;
                  if(skillData.branch_points == lastTier && skillData.newValue > 0)
                  {
                     lastUnlocked = true;
                  }
               }
               else
               {
                  break;
               }
               value += skillData.newValue;
            }
         }
         data.points = points;
         data.lastUnlocked = lastUnlocked;
         return data;
      }
      
      // The points spent since the last Confirm: below 0 when more were taken back than spent.
      private function getSpendPoints() : int
      {
         var value:int = 0;
         for(var j:uint = 0; j < this._skillList.length; j++)
         {
            var _currentSkills:Array = this._skillList[j];
            if(!_currentSkills)
            {
               continue;
            }
            {
               var l:uint = _currentSkills.length;
               for(var i:uint = 0; i < l; i++)
               {
                  var skillData:Object = _currentSkills[i];
                  if(skillData)
                  {
                     // the own points only: the set's are not the account's to spend
                     value += int(skillData.newValue) - int(skillData.newSetValue) - (int(skillData.value) - int(skillData.setValue));
                  }
               }
            }
         }
         return value;
      }
      
      private function getBranchPoints() : uint
      {
         var _currentSkills:Array = this._skillList[this._activeSkillBranch];
         var l:uint = _currentSkills.length;
         var value:uint = 0;
         for(var i:uint = 0; i < l; i++)
         {
            var skillData:Object = _currentSkills[i];
            if(skillData)
            {
               value += skillData.newValue;
            }
         }
         return value;
      }
      
      public function fillSkillsProperties(value:Array) : void
      {
         trace("fillSkillsProperties");
         if(!this._others)
         {
            _treeProps = value;
         }
         var l:uint = value.length;
         _skillsArray = new Array();
         var branchEnabled:Object = new Object();
         for(var i:uint = 0; i < l; i++)
         {
            var skillData:Object = value[i];
            Util.logObject(skillData);
            this._skillsPropDict[skillData.id] = skillData;
            SkillNames.record(skillData.id,skillData.name);
            SkillBuilds.recordSkill(skillData);
            branchEnabled[skillData.branch] = true;
            this._skillsArray[i] = {
               id:skillData.id,
               branch:skillData.branch,
               value:0,
               maxValue:skillData.max_value,
               enabled:true,
               name:skillData.name,
               description_1:skillData.description_1,
               description_2:skillData.description_2
            };
         }
         if(this.skillsTabPage.dataProvider)
         {
            for(i = 0; i < this.skillsTabPage.dataProvider.length; i++)
            {
               if(this.skillsTabPage && this.skillsTabPage.dataProvider[i])
               {
                  this.skillsTabPage.dataProvider[i].enabled = branchEnabled[i] == true;
               }
            }
            this.skillsTabPage.dataProvider.invalidate();
         }
         this.fillSkills(this._skillsArray);
         this.drawBuildTabs();
      }
      
      public function fillSkillsProgress(value:Array) : void
      {
         if(!this._others)
         {
            _treeProgress = value;
         }
         _skillsProgressArray = value;
         var progressData:Object = this._skillsProgressArray[this._activeSkillBranch];
         if(progressData)
         {
            this.progressIndicator.maximum = this.SKILL_LEVELS + 1;
            this.setSkillProgress(progressData.points);
         }
         trace("fillSkillsProgress");
         var skillsProvider:DataProvider = this.skillsTabPage.dataProvider as DataProvider;
         if(skillsProvider)
         {
            for(var i:uint = 0; i < value.length; i++)
            {
               progressData = value[i];
               Util.logObject(progressData);
               for(var j:uint = 0; j < skillsProvider.length; j++)
               {
                  if(skillsProvider[j].id == progressData.id)
                  {
                     this.skillsTabPage.dataProvider[j].name = progressData.name;
                  }
               }
            }
            this.skillsTabPage.dataProvider.invalidate();
         }
      }
      
      public function fillSkills(value:Array) : void
      {
         trace("fillSkills:",this.points_aviable);
         _skillsArray = value;
         _skillList = [[],[],[],[],[]];
         var l:uint = this._skillsArray.length;
         for(var i:uint = 0; i < l; i++)
         {
            var skillData:Object = this._skillsArray[i];
            Util.logObject(skillData);
            if(skillData)
            {
               var skillProp:Object = this._skillsPropDict[skillData.id];
               if(skillProp == null)
               {
                  continue;
               }
               var skillTab:int = skillProp.branch == undefined ? (uint(skillData.id / 100) - 1) : (skillProp.branch);
               trace("Skill::fillSkill",skillData.id,skillData.value,skillData.enabled,skillTab);
               if(skillTab < 0 || skillTab > this._skillList.length - 1)
               {
                  trace("wrongSkillTab");
               }
               else
               {
                  // the exe's ranks are the build's own: the set's shown are srp's list's
                  this.takeRanks(skillData,int(skillData.value),this.shownSetRank(SkillBuilds.shown(),skillData.id,skillTab),skillTab);
                  skillData.maxValue = skillProp.max_value;
                  skillData.name = skillProp.name;
                  skillData.branch = skillProp.branch;
                  skillData.description_1 = skillProp.description_1;
                  skillData.description_2 = skillProp.description_2;
                  skillData.icon = skillProp.icon;
                  skillData.level = skillProp.row;
                  skillData.max_value = skillProp.max_value;
                  skillData.antiskills = skillProp.antiskills;
                  skillData.branch_points = skillProp.branch_points;
                  this._skillList[skillTab].push(skillData);
               }
            }
         }
         if(this.skillsTabPage.selectedIndex == -1)
         {
            this.skillsTabPage.selectedIndex = 0;
         }
         else
         {
            this.fillSkillsList(this._activeSkillBranch);
         }
      }
      
      private function updateSkillsData(e:IndexEvent) : void
      {
         _activeSkillBranch = e.index;
         this.selectedTabGlow.width = 214;
         this.selectedTabGlow.mouseEnabled = false;
         this.selectedTabGlow.x = this.skillsTabPage.x + this.skillsTabPage.buttonWidth * e.index - 50;
         this.fillSkillsList(this._activeSkillBranch);
      }
      
      private function fillSkillsList(index:int) : void
      {
         if(!this._skillList || index == -1)
         {
            return;
         }
         // The renderers are refilled (another tab, the server's skills, Cancel).
         this.hideRefusal();
         var _currentSkills:Array = this._skillList[index];
         this._skillContainer.x = 50;
         this._skillContainer.y = this._treeY;
         var RENDERER_STEP_H:uint = 120;
         var RENDERER_STEP_V:Number = this._stepV;
         var renderer:MovieClip;
         var l:uint = _currentSkills.length;
         trace("fillSkillsList",index);
         for(var i:uint = 0; i < l; i++)
         {
            var skillData:Object = _currentSkills[i];
            if(!this._skillRenderers[i])
            {
               trace("fillSkillsList::createRenderer");
               this._skillRenderers[i] = new this._skillClassRenderer();
            }
            renderer = this._skillRenderers[i];
            if(!renderer.parent)
            {
               this._skillContainer.addChild(renderer);
            }
            var skillProp:Object = this._skillsPropDict[skillData.id];
            renderer.x = RENDERER_STEP_H * (skillProp.column - 1);
            renderer.y = RENDERER_STEP_V * (skillProp.row - 1);
            var skillRenderer:ISkillRenderer = this._skillRenderers[i];
            skillRenderer.data = skillData;
            skillRenderer.invalidateData();
            skillRenderer.lock(false);
         }
         while(i < this._skillRenderers.length)
         {
            renderer = this._skillRenderers[i];
            if(this._skillContainer.contains(renderer))
            {
               this._skillContainer.removeChild(renderer);
            }
            i++;
         }
         var progressData:Object = this._skillsProgressArray[index];
         trace("fillSkillsList::progressData",progressData);
         var branchPoints:uint = this.getBranchPoints();
         this.setSkillProgress(branchPoints);
         this.handleAntiskills();
         this.checkButton();
      }
      
      public function lock(value:Boolean) : void
      {
         var newAlpha:Number = value ? 0.5 : 1;
         var itemsEnabled:Boolean = !value;
         this.btn_set.mouseEnabled = itemsEnabled;
         this.btn_set.alpha = newAlpha;
         this.btn_cancel.mouseEnabled = itemsEnabled;
         this.btn_cancel.alpha = newAlpha;
         this.btn_reroll.mouseEnabled = itemsEnabled;
         this.btn_reroll.alpha = newAlpha;
         for(var i:uint = 0; i < this._branches.length; i++)
         {
            var br:* = this._branches[i];
            br.mouseEnabled = itemsEnabled;
            br.alpha = newAlpha;
         }
      }
      
      public function setNameChangeAnswer(value:Boolean, message:String) : void
      {
         if(this._enterName)
         {
            if(value)
            {
               MainScene.stage.removeChild(this._enterName);
            }
            else
            {
               this._enterName.textField_error.text = message;
            }
         }
      }
      
      public function setName(value:String) : void
      {
         trace("CW:updateNickName setName",value);
      }
      
      public function showTitulList(event:MouseEvent) : void
      {
         var _avatarstitulList:Array;
         var _objectD:Object;
         var i:int;
         var _object:Object;
         if(!this.titulList.visible)
         {
            _avatarstitulList = new Array();
            _objectD = {name:"нет титула"};
            _avatarstitulList.push(_objectD);
            for(i = 0; i < 10; i++)
            {
               _object = {name:"Титул №" + i.toString()};
               _avatarstitulList.push(_object);
            }
            event.stopImmediatePropagation();
            this.titulList.addEventListener(MouseEvent.CLICK,this.onStageClickTitul);
            stage.addEventListener(MouseEvent.CLICK,this.onStageClickTitul);
            this.titulList.visible = true;
            this.titulList.list.dataProvider = new DataProvider(_avatarstitulList);
         }
         else
         {
            this.hideTituls();
         }
      }
      
      public function showEditName(event:ButtonEvent) : void
      {
         if(!this._enterName)
         {
            _enterName = new MovieClip();
         }
         MainScene.stage.addChild(this._enterName);
         MainScene.layout.reset();
      }
      
      public function apply_char_stats(value:Array) : void
      {
         trace("CW:apply_char_stats_len:",value.length);
         for(var i:uint = 0; i < value.length; i++)
         {
            for(var k:uint = 0; k < this._startStats.length; k++)
            {
               if(this._startStats[k].prop_id == value[i].prop_id)
               {
                  this._startStats[k].new_value = value[i].prop_value;
               }
            }
         }
      }
      
      protected function resetProps() : void
      {
         for(var k:uint = 0; k < this._startStats.length; k++)
         {
            this._startStats[k].new_value = this._startStats[k].prop_value;
         }
      }
      
      public function setPropsDescriptor(value:PropertiesDescriptor) : void
      {
         _propsDescriptor = value;
      }
      
      public function setCharacteristics(value:Array) : void
      {
         trace("setCharacteristics::",value ? value.length : "null");
         for(var k:uint = 0; k < value.length; k++)
         {
            var data:Object = value[k];
            var propDescription:Object = this._propsDescriptor.getPropertyDescription(data.prop_id);
            data.new_value = data.prop_value;
            if(propDescription.direction == PropertyDirection.HIGHER_IS_BETTER)
            {
               data.prefix = data.prop_value >= 0 ? "+" : "";
            }
            else
            {
               data.prefix = "-";
            }
            trace("setCharacteristics::iterate",data.prop_id,propDescription ? propDescription.direction : "nl",data.prop_value);
            data.name = propDescription.prop_name;
            data.direction = propDescription.direction;
            if(propDescription.postfix != undefined)
            {
               data.postfix = propDescription.postfix;
            }
            else
            {
               data.postfix = "";
            }
         }
         _startStats = value;
      }
      
      public function setAchievements(p:Array) : void
      {
      }
      
      public function setData(value:Object) : void
      {
         var branchPoints:uint;
         trace("CW:SetDataCharWindow");
         _data = value;
         if(value.points_available != undefined)
         {
            this.setPoints(value.points_available);
            branchPoints = this.getBranchPoints();
            this.setSkillProgress(branchPoints);
         }
         if(value.trees != undefined)
         {
            trace("CW:updateTress");
            points_aviable = value.points_available;
            this.updatePerkTrees(value.trees);
         }
         if(value.points_unlocked != undefined)
         {
         }
         if(value.perks != undefined)
         {
            this.updatePerks(value.perks);
         }
         if(value.experience_next_level != 0)
         {
            if(value.experience_delta != undefined)
            {
               if(value.experience_delta > value.experience_current)
               {
                  value.experience_delta = value.experience_current;
               }
            }
         }
         this.checkButton();
      }
      
      public function createPerkTree(value:Object) : void
      {
         this._treesData.push(value);
         this.createPerkTrees(this._treesData);
      }
      
      public function set_char_stats(value:Array) : void
      {
         this.setCharacteristics(value);
      }
      
      protected function updateProps() : void
      {
         var br:Array = [];
         for(var k:uint = 0; k < this._branches.length; k++)
         {
            var branch:* = this._branches[k];
            br.push({
               id:branch.getData().id,
               value:branch.selectedIndex
            });
         }
         ExternalInterface.call("on_skills_tree_selection_changed",br);
      }
      
      protected function onRenderProps(e:Event) : void
      {
         removeEventListener(Event.RENDER,this.onRenderProps);
         this.updateProps();
      }
      
      protected function onPerkUpdate(e:Event) : void
      {
         var branchOrigin:* = e.target;
         addEventListener(Event.RENDER,this.onRenderProps);
      }
      
      protected function createStats(value:Object) : void
      {
         var count:int = (value.opened);
         var item_data:Array = value.slots[0].properties;
         if(!item_data)
         {
            return;
         }
         for(var s:* in item_data)
         {
            var prop_value:Object = item_data[s];
            prop_value.value = 0;
            prop_value.new_value = 0;
            this._perkItems.push(prop_value);
         }
      }
      
      public function createPerkTrees(value:Array) : void
      {
         var _br_sy:int = 300;
         var _br_margin:int = 150;
         for(var i:int = 0; i < value.length; i++)
         {
            if(this._branches.length <= i || !this._branches[i])
            {
               trace("CW:creating new branch!");
               var br:* = new MovieClip();
               br.addEventListener(Event.CHANGE,this.onPerkUpdate);
               br.rotation = 90;
               this._branches.push(br);
               br.name = "perk_tress_" + String(i);
               br.index = i;
               this._branchesDict[value[i].id] = br;
               var ch:MovieClip = br.getChildByName("icon") as MovieClip;
               if(ch)
               {
                  ch.gotoAndStop(i + 1);
               }
               br.setData(value[i]);
               this.createStats(value[i]);
               addChild(br);
               br.unlock(0);
            }
            else
            {
               br = this._branches[i];
            }
            br.scaleX = 1.6;
            br.scaleY = 1.6;
            br.x = 610 + _br_margin * i;
            br.y = 130;
            addChild(br);
         }
         _charStats = new DataProvider(this._perkItems);
      }
      
      public function checkButton() : void
      {
         this.btn_set.enabled = false;
         this.btn_cancel.enabled = false;
         var skillsData:Object = this._skillsProgressArray[this._activeSkillBranch];
         if(skillsData)
         {
            trace("CW::checkButton");
            Util.logObject(skillsData);
            this.btn_reroll.enabled = skillsData.points > 0;
         }
         var l:uint = this._skillsArray.length;
         for(var i:uint = 0; i < l; i++)
         {
            var rendererData:Object = this._skillsArray[i];
            if(rendererData.value != rendererData.newValue || int(rendererData.setValue) != int(rendererData.newSetValue))
            {
               this.btn_set.enabled = true;
               this.btn_cancel.enabled = true;
               break;
            }
         }
         if(!this._branches)
         {
            return;
         }
         for(var j:int = 0; j < this._branches.length; j++)
         {
            var br:* = this._branches[j];
            if((br.anyChanges()))
            {
               this.btn_set.enabled = true;
               this.btn_cancel.enabled = true;
               break;
            }
         }
         for(j = 0; j < this._branches.length; j++)
         {
            br = this._branches[j];
            if(br.getData().openedOrigin > 0)
            {
               this.btn_reroll.enabled = true;
               break;
            }
         }
      }
      
      // Another player's window has nothing pending, and is no lobby window (MainScene.activeWindow).
      override public function closeWindow(e:Event = null) : void
      {
         if(this._others)
         {
            visible = false;
            dispatchEvent(new Event(Event.CLOSE));
            return;
         }
         super.closeWindow(e);
         if(this.btn_cancel.enabled)
         {
            this.cancelChanges(null);
         }
      }
      
      protected function showAvatars(event:MouseEvent) : void
      {
         var _avatars:Array;
         var i:int;
         var icon:MovieClip;
         var _object:Object;
         if(!this.avatarList.visible)
         {
            _avatars = new Array();
            for(i = 0; i < 10; i++)
            {
               icon = new MovieClip();
               icon.gotoAndStop(i % 2 + 1);
               _object = {
                  name:"Нагибатель",
                  icon:icon
               };
               _avatars.push(_object);
            }
            event.stopImmediatePropagation();
            this.avatarList.addEventListener(MouseEvent.CLICK,this.onStageClick);
            stage.addEventListener(MouseEvent.CLICK,this.onStageClick);
            addChild(this.avatarList);
            this.avatarList.visible = true;
            this.avatarList.list.dataProvider = new DataProvider(_avatars);
         }
         else
         {
            this.hideAvatars();
         }
      }
      
      protected function onStageClick(e:MouseEvent) : void
      {
         if(!stage)
         {
            return;
         }
         if(stage.focus === this.avatarList)
         {
            return;
         }
         if(e.currentTarget == this.avatarList)
         {
            e.stopImmediatePropagation();
         }
         else
         {
            this.hideAvatars();
         }
      }
      
      protected function hideAvatars(event:MouseEvent = null) : void
      {
         this.avatarList.removeEventListener(MouseEvent.CLICK,this.onStageClick);
         stage.removeEventListener(MouseEvent.CLICK,this.onStageClick);
         this.avatarList.visible = false;
      }
      
      protected function hideTituls(event:MouseEvent = null) : void
      {
         this.titulList.removeEventListener(MouseEvent.CLICK,this.onStageClickTitul);
         stage.removeEventListener(MouseEvent.CLICK,this.onStageClickTitul);
         this.titulList.visible = false;
      }
      
      protected function setNewTitul(event:MouseEvent) : void
      {
         var _list:TileListSmoothR = this.titulList.list;
         var _render:* = _list.getRendererAt(_list.selectedIndex,_list.scrollPosition);
         this.hideTituls();
      }
      
      protected function setNewAvatar(event:MouseEvent) : void
      {
         var _list:TileListSmoothR = this.avatarList.list;
         var _render:* = _list.getRendererAt(_list.selectedIndex,_list.scrollPosition);
         this.hideAvatars();
      }
      
      protected function onStageClickTitul(e:MouseEvent) : void
      {
         if(!stage)
         {
            return;
         }
         if(stage.focus === this.titulList)
         {
            return;
         }
         if(e.currentTarget == this.titulList)
         {
            e.stopImmediatePropagation();
         }
         else
         {
            this.hideTituls();
         }
      }
      
      protected function scrollAchiv(event:ButtonEvent) : void
      {
      }
      
      protected function saveChanges(e:ButtonEvent = null) : void
      {
         trace("cleanUpSkills",this.newSkills.length);
         this.newSkills.length = 0;
         var l:uint = this._skillsArray.length;
         for(var i:int = 0; i < this._skillsArray.length; i++)
         {
            var skill:Object = this._skillsArray[i];
            var own:int = int(skill.newValue) - int(skill.newSetValue);
            if(own > 0)
            {
               this.newSkills.push({
                  id:uint(skill.id),
                  value:uint(own)
               });
            }
            if(int(skill.newSetValue) > 0)
            {
               this.newSkills.push({
                  id:uint(SET_RANK_IDS + int(skill.id)),
                  value:uint(skill.newSetValue)
               });
            }
         }
         // The set ranks of trees no kit of the loadout has a set of now: kept as they are (the
         // request is the build's whole).
         var kept:Object = SkillBuilds.setRanks(SkillBuilds.shown());
         for(var id:String in kept)
         {
            if(SkillBuilds.pool(int(int(id) / 100)) == null && int(kept[id]) > 0)
            {
               this.newSkills.push({
                  id:uint(SET_RANK_IDS + int(id)),
                  value:uint(kept[id])
               });
            }
         }
         for(i = 0; i < this.newSkills.length; i++)
         {
            trace("Skills::saveChanges_for",this.newSkills[i].id,"new value::",this.newSkills[i].value);
         }
         ExternalInterface.call("apply_skills",this.newSkills);
         this.btn_set.enabled = false;
         this.btn_cancel.enabled = false;
         trace("changesSaved");
      }
      
      // A skills reset is free and asks nothing (the owner, 2026-11-08: "user presses reset and it
      // resets by itself immediately", "there should be no confirmation at all"): the button resets the
      // open branch at once, paid in silver (MoneyType.REGULAR) as the dialog's OK did, for 0.
      protected function rerollChanges(e:ButtonEvent) : void
      {
         ExternalInterface.call("reroll_ok_clicked",uint(this._activeSkillBranch),uint(MoneyType.REGULAR));
      }
      
      protected function cancelChanges(e:ButtonEvent) : void
      {
         var l:uint = this._skillsArray.length;
         for(var i:int = 0; i < this._skillsArray.length; i++)
         {
            var skill:Object = this._skillsArray[i];
            skill.newValue = skill.value;
            skill.newSetValue = int(skill.setValue);
            skill.newOwn = int(skill.value) - int(skill.setValue);
         }
         if(this._data)
         {
            this.setPoints(this._data.points_available);
         }
         this.fillSkillsList(this._activeSkillBranch);
         this.btn_set.enabled = false;
         this.btn_cancel.enabled = false;
      }
      
      protected function setPoints(value:int) : void
      {
         trace("setPoints",value);
         this.point_available_value.text = value.toString();
         points_aviable = value;
      }
      
      protected function updatePerks(value:Array) : void
      {
         this.btn_set.enabled = false;
         this.btn_cancel.enabled = false;
         for(var j:int = 0; j < this._branches.length; j++)
         {
            var br:* = this._branches[j];
            br.selectPerks(value);
         }
      }
      
      protected function updatePerkTrees(value:Array) : void
      {
         for(var j:int = 0; j < this._branches.length; j++)
         {
            var br:* = this._branches[j];
            br.unlock(0);
         }
         if(value.length == 0)
         {
            this.resetProps();
         }
         trace("CW:updatePerkTrees",value.length);
         for(var i:int = 0; i < value.length; i++)
         {
            br = this._branchesDict[value[i].id];
            br.unlock(value[i].points);
         }
      }
      
      protected function checkPoints() : void
      {
         var totalSelected:int = 0;
         for(var i:int = 0; i < this._branches.length; i++)
         {
            var br:* = this._branches[i];
            totalSelected += br.getDiff();
         }
         trace("checkPoints");
         this.setPoints(this._data.points_available - totalSelected);
      }
   }
}

